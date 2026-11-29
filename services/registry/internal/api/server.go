package api

import (
	"crypto/ed25519"
	"crypto/rand"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"net/http"
	"os"
	"strconv"
	"strings"
	"sync/atomic"
	"time"

	"github.com/strataui/slate/services/registry/internal/auth"
	"github.com/strataui/slate/services/registry/internal/blob"
	"github.com/strataui/slate/services/registry/internal/model"
	"github.com/strataui/slate/services/registry/internal/ratelimit"
	"github.com/strataui/slate/services/registry/internal/slx"
	"github.com/strataui/slate/services/registry/internal/store"
)

// Server wires the Extension Registry HTTP REST API, signing keys, storage, and metrics.
type Server struct {
	store       store.Store
	blobs       blob.Store
	pubKey      ed25519.PublicKey
	privKey     ed25519.PrivateKey
	limiter     *ratelimit.Limiter
	logger      *slog.Logger
	openAPIPath string

	reqTotal     atomic.Int64
	publishTotal atomic.Int64
	dlTotal      atomic.Int64
	startedAt    time.Time
}

type Config struct {
	Store       store.Store
	Blobs       blob.Store
	PubKey      ed25519.PublicKey
	PrivKey     ed25519.PrivateKey
	RatePerMin  int
	RateBurst   int
	Logger      *slog.Logger
	OpenAPIPath string
}

func NewServer(cfg Config) *Server {
	logger := cfg.Logger
	if logger == nil {
		logger = slog.Default()
	}
	return &Server{
		store:       cfg.Store,
		blobs:       cfg.Blobs,
		pubKey:      cfg.PubKey,
		privKey:     cfg.PrivKey,
		limiter:     ratelimit.New(cfg.RatePerMin, cfg.RateBurst),
		logger:      logger,
		openAPIPath: cfg.OpenAPIPath,
		startedAt:   time.Now().UTC(),
	}
}

// Handler builds the full Go 1.25 net/http router with logging, CORS, and rate-limiting middleware.
func (s *Server) Handler() http.Handler {
	mux := http.NewServeMux()

	mux.HandleFunc("GET /healthz", s.handleHealth)
	mux.HandleFunc("GET /readyz", s.handleReady)
	mux.HandleFunc("GET /metrics", s.handleMetrics)
	mux.HandleFunc("GET /openapi.yaml", s.handleOpenAPI)

	mux.HandleFunc("GET /api/v1/public-key", s.handlePublicKey)
	mux.HandleFunc("POST /api/v1/auth/register", s.handleRegister)
	mux.HandleFunc("POST /api/v1/auth/login", s.handleLogin)
	mux.HandleFunc("POST /api/v1/auth/tokens", s.handleCreateToken)

	mux.HandleFunc("GET /api/v1/extensions", s.handleSearchExtensions)
	mux.HandleFunc("POST /api/v1/extensions/publish", s.handlePublish)
	mux.HandleFunc("POST /api/v1/extensions/updates", s.handleUpdates)
	mux.HandleFunc("GET /api/v1/extensions/{id}", s.handleGetExtension)
	mux.HandleFunc("GET /api/v1/extensions/{id}/{version}/download", s.handleDownload)
	mux.HandleFunc("POST /api/v1/extensions/{id}/{version}/yank", s.handleYank)

	wrapped := s.limiter.Middleware(mux)
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		s.reqTotal.Add(1)
		w.Header().Set("Access-Control-Allow-Origin", "*")
		w.Header().Set("Access-Control-Allow-Methods", "GET, POST, OPTIONS")
		w.Header().Set("Access-Control-Allow-Headers", "Authorization, Content-Type")
		if r.Method == http.MethodOptions {
			w.WriteHeader(http.StatusNoContent)
			return
		}
		start := time.Now()
		wrapped.ServeHTTP(w, r)
		s.logger.Info("http", "method", r.Method, "path", r.URL.Path, "ms", time.Since(start).Milliseconds())
	})
}

func (s *Server) handleHealth(w http.ResponseWriter, _ *http.Request) {
	writeJSON(w, http.StatusOK, map[string]any{"status": "ok"})
}

func (s *Server) handleReady(w http.ResponseWriter, _ *http.Request) {
	exts, vers, dls := s.store.Stats()
	writeJSON(w, http.StatusOK, map[string]any{
		"status":     "ready",
		"extensions": exts,
		"versions":   vers,
		"downloads":  dls,
	})
}

func (s *Server) handleMetrics(w http.ResponseWriter, _ *http.Request) {
	exts, vers, dls := s.store.Stats()
	w.Header().Set("Content-Type", "text/plain; version=0.0.4; charset=utf-8")
	_, _ = fmt.Fprintf(w,
		"# TYPE strata_registry_requests_total counter\n"+
			"strata_registry_requests_total %d\n"+
			"# TYPE strata_registry_publishes_total counter\n"+
			"strata_registry_publishes_total %d\n"+
			"# TYPE strata_registry_downloads_total counter\n"+
			"strata_registry_downloads_total %d\n"+
			"# TYPE strata_registry_extensions_count gauge\n"+
			"strata_registry_extensions_count %d\n"+
			"# TYPE strata_registry_versions_count gauge\n"+
			"strata_registry_versions_count %d\n"+
			"# TYPE strata_registry_catalog_downloads gauge\n"+
			"strata_registry_catalog_downloads %d\n"+
			"# TYPE strata_registry_uptime_seconds gauge\n"+
			"strata_registry_uptime_seconds %.1f\n",
		s.reqTotal.Load(),
		s.publishTotal.Load(),
		s.dlTotal.Load(),
		exts,
		vers,
		dls,
		time.Since(s.startedAt).Seconds(),
	)
}

func (s *Server) handleOpenAPI(w http.ResponseWriter, _ *http.Request) {
	if s.openAPIPath != "" {
		if raw, err := os.ReadFile(s.openAPIPath); err == nil {
			w.Header().Set("Content-Type", "application/yaml; charset=utf-8")
			w.WriteHeader(http.StatusOK)
			_, _ = w.Write(raw)
			return
		}
	}
	w.Header().Set("Content-Type", "application/yaml; charset=utf-8")
	w.WriteHeader(http.StatusOK)
	_, _ = w.Write([]byte("openapi: 3.1.0\ninfo:\n  title: Strata Extension Registry\n  version: 1.0.0\n"))
}

func (s *Server) handlePublicKey(w http.ResponseWriter, _ *http.Request) {
	writeJSON(w, http.StatusOK, map[string]any{
		"algorithm":      "Ed25519",
		"public_key_b64": base64.StdEncoding.EncodeToString(s.pubKey),
	})
}

func (s *Server) handleRegister(w http.ResponseWriter, r *http.Request) {
	var body struct {
		Handle      string `json:"handle"`
		DisplayName string `json:"display_name"`
		Email       string `json:"email"`
		Password    string `json:"password"`
	}
	if err := json.NewDecoder(io.LimitReader(r.Body, 1<<20)).Decode(&body); err != nil {
		writeErr(w, http.StatusBadRequest, "invalid JSON payload")
		return
	}
	body.Handle = strings.TrimSpace(strings.ToLower(body.Handle))
	body.Email = strings.TrimSpace(strings.ToLower(body.Email))
	if body.Handle == "" || body.Email == "" || len(body.Password) < 6 {
		writeErr(w, http.StatusBadRequest, "handle, email, and password (min 6 chars) are required")
		return
	}
	if body.DisplayName == "" {
		body.DisplayName = body.Handle
	}
	hash, err := auth.HashPassword(body.Password)
	if err != nil {
		writeErr(w, http.StatusInternalServerError, "password hashing failed")
		return
	}
	pub := model.Publisher{
		ID:           randomID("pub"),
		Handle:       body.Handle,
		DisplayName:  body.DisplayName,
		Email:        body.Email,
		PasswordHash: hash,
		Verified:     true,
		CreatedAt:    time.Now().UTC(),
	}
	if err := s.store.CreatePublisher(pub); err != nil {
		if errors.Is(err, store.ErrConflict) {
			writeErr(w, http.StatusConflict, "publisher handle or email already exists")
			return
		}
		writeErr(w, http.StatusInternalServerError, err.Error())
		return
	}

	plainTok, tokHash, err := auth.GenerateToken()
	if err != nil {
		writeErr(w, http.StatusInternalServerError, "token generation failed")
		return
	}
	_ = s.store.CreateToken(model.APIToken{
		ID:          randomID("tok"),
		PublisherID: pub.ID,
		Name:        "initial-token",
		TokenHash:   tokHash,
		Scopes:      []string{"publish", "yank", "tokens"},
		CreatedAt:   time.Now().UTC(),
	})

	pub.PasswordHash = ""
	writeJSON(w, http.StatusCreated, map[string]any{
		"publisher": pub,
		"token":     plainTok,
	})
}

func (s *Server) handleLogin(w http.ResponseWriter, r *http.Request) {
	var body struct {
		Handle   string `json:"handle"`
		Password string `json:"password"`
	}
	if err := json.NewDecoder(io.LimitReader(r.Body, 1<<20)).Decode(&body); err != nil {
		writeErr(w, http.StatusBadRequest, "invalid JSON payload")
		return
	}
	pub, err := s.store.GetPublisherByHandle(strings.TrimSpace(body.Handle))
	if err != nil || !auth.VerifyPassword(body.Password, pub.PasswordHash) {
		writeErr(w, http.StatusUnauthorized, "invalid credentials")
		return
	}
	plainTok, tokHash, err := auth.GenerateToken()
	if err != nil {
		writeErr(w, http.StatusInternalServerError, "token generation failed")
		return
	}
	_ = s.store.CreateToken(model.APIToken{
		ID:          randomID("tok"),
		PublisherID: pub.ID,
		Name:        "login-session",
		TokenHash:   tokHash,
		Scopes:      []string{"publish", "yank", "tokens"},
		CreatedAt:   time.Now().UTC(),
	})
	pub.PasswordHash = ""
	writeJSON(w, http.StatusOK, map[string]any{
		"publisher": pub,
		"token":     plainTok,
	})
}

func (s *Server) handleCreateToken(w http.ResponseWriter, r *http.Request) {
	_, pub, err := s.authenticate(r)
	if err != nil {
		writeErr(w, http.StatusUnauthorized, err.Error())
		return
	}
	var body struct {
		Name   string   `json:"name"`
		Scopes []string `json:"scopes"`
	}
	_ = json.NewDecoder(io.LimitReader(r.Body, 1<<20)).Decode(&body)
	if body.Name == "" {
		body.Name = "ci-token"
	}
	if len(body.Scopes) == 0 {
		body.Scopes = []string{"publish"}
	}
	plainTok, tokHash, err := auth.GenerateToken()
	if err != nil {
		writeErr(w, http.StatusInternalServerError, "token generation failed")
		return
	}
	tok := model.APIToken{
		ID:          randomID("tok"),
		PublisherID: pub.ID,
		Name:        body.Name,
		TokenHash:   tokHash,
		Scopes:      body.Scopes,
		CreatedAt:   time.Now().UTC(),
	}
	if err := s.store.CreateToken(tok); err != nil {
		writeErr(w, http.StatusInternalServerError, err.Error())
		return
	}
	writeJSON(w, http.StatusCreated, map[string]any{
		"id":     tok.ID,
		"name":   tok.Name,
		"scopes": tok.Scopes,
		"token":  plainTok,
	})
}

func (s *Server) authenticate(r *http.Request) (model.APIToken, model.Publisher, error) {
	plain, err := auth.ExtractBearer(r)
	if err != nil {
		return model.APIToken{}, model.Publisher{}, err
	}
	tok, pub, err := s.store.LookupToken(auth.HashToken(plain))
	if err != nil {
		return model.APIToken{}, model.Publisher{}, errors.New("invalid or revoked API token")
	}
	return tok, pub, nil
}

func (s *Server) handleSearchExtensions(w http.ResponseWriter, r *http.Request) {
	q := r.URL.Query()
	limit, _ := strconv.Atoi(q.Get("limit"))
	offset, _ := strconv.Atoi(q.Get("offset"))
	items, total, err := s.store.SearchExtensions(model.SearchParams{
		Query:    q.Get("q"),
		Category: q.Get("category"),
		Sort:     q.Get("sort"),
		Limit:    limit,
		Offset:   offset,
	})
	if err != nil {
		writeErr(w, http.StatusInternalServerError, err.Error())
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{
		"total":      total,
		"extensions": items,
	})
}

func (s *Server) handleGetExtension(w http.ResponseWriter, r *http.Request) {
	id := r.PathValue("id")
	ext, err := s.store.GetExtension(id)
	if err != nil {
		if errors.Is(err, store.ErrNotFound) {
			writeErr(w, http.StatusNotFound, "extension not found")
			return
		}
		writeErr(w, http.StatusInternalServerError, err.Error())
		return
	}
	writeJSON(w, http.StatusOK, ext)
}

func (s *Server) handlePublish(w http.ResponseWriter, r *http.Request) {
	_, pub, err := s.authenticate(r)
	if err != nil {
		writeErr(w, http.StatusUnauthorized, err.Error())
		return
	}

	var rawSLX []byte
	ct := r.Header.Get("Content-Type")
	if strings.HasPrefix(ct, "multipart/form-data") {
		if err := r.ParseMultipartForm(slx.MaxArchive); err != nil {
			writeErr(w, http.StatusBadRequest, "failed parsing multipart form")
			return
		}
		file, _, err := r.FormFile("package")
		if err != nil {
			file, _, err = r.FormFile("file")
		}
		if err != nil {
			writeErr(w, http.StatusBadRequest, "multipart upload missing 'package' file field")
			return
		}
		defer file.Close()
		rawSLX, err = io.ReadAll(io.LimitReader(file, slx.MaxArchive+1))
		if err != nil {
			writeErr(w, http.StatusBadRequest, "failed reading uploaded package")
			return
		}
	} else {
		rawSLX, err = io.ReadAll(io.LimitReader(r.Body, slx.MaxArchive+1))
		if err != nil {
			writeErr(w, http.StatusBadRequest, "failed reading request body")
			return
		}
	}

	// Validate, compute canonical payload, sign with server Ed25519 private key, and repackage.
	signedPkg, err := slx.SignAndRepackage(rawSLX, s.privKey)
	if err != nil {
		writeErr(w, http.StatusBadRequest, err.Error())
		return
	}

	// Enforce publisher namespace matching (`<handle>.<name>` or explicit publisher).
	if !strings.HasPrefix(strings.ToLower(signedPkg.Manifest.ID), strings.ToLower(pub.Handle)+".") {
		writeErr(w, http.StatusForbidden, fmt.Sprintf("extension id %q must start with your publisher handle '%s.'", signedPkg.Manifest.ID, pub.Handle))
		return
	}

	blobSHA, err := s.blobs.Put(signedPkg.Manifest.ID, signedPkg.Manifest.Version, signedPkg.RawBytes)
	if err != nil {
		writeErr(w, http.StatusInternalServerError, fmt.Sprintf("blob store failed: %v", err))
		return
	}

	cats := signedPkg.Manifest.Categories
	if len(cats) == 0 {
		cats = []string{"Other"}
	}
	caps := signedPkg.Manifest.Capabilities
	if caps == nil {
		caps = []string{}
	}

	ext := model.Extension{
		ID:           signedPkg.Manifest.ID,
		PublisherID:  pub.ID,
		Publisher:    pub.DisplayName,
		Name:         signedPkg.Manifest.Name,
		Description:  signedPkg.Manifest.Description,
		Runtime:      signedPkg.Manifest.Runtime,
		Categories:   cats,
		Capabilities: caps,
	}
	ver := model.ExtensionVersion{
		ExtensionID:  signedPkg.Manifest.ID,
		Version:      signedPkg.Manifest.Version,
		SHA256:       blobSHA,
		SignatureB64: signedPkg.SignatureB64,
		SizeBytes:    int64(len(signedPkg.RawBytes)),
		Readme:       signedPkg.Readme,
		ManifestJSON: string(signedPkg.ManifestJSON),
		Yanked:       false,
		PublishedAt:  time.Now().UTC(),
	}

	if err := s.store.PublishExtensionVersion(ext, ver); err != nil {
		if errors.Is(err, store.ErrConflict) {
			writeErr(w, http.StatusConflict, fmt.Sprintf("version %s already published", ver.Version))
			return
		}
		writeErr(w, http.StatusForbidden, err.Error())
		return
	}

	s.publishTotal.Add(1)
	writeJSON(w, http.StatusCreated, map[string]any{
		"id":            ver.ExtensionID,
		"version":       ver.Version,
		"sha256":        ver.SHA256,
		"signature_b64": ver.SignatureB64,
		"size_bytes":    ver.SizeBytes,
	})
}

func (s *Server) handleDownload(w http.ResponseWriter, r *http.Request) {
	id := r.PathValue("id")
	version := r.PathValue("version")
	ver, err := s.store.GetExtensionVersion(id, version)
	if err != nil {
		writeErr(w, http.StatusNotFound, "extension version not found")
		return
	}
	data, err := s.blobs.Get(id, version)
	if err != nil {
		writeErr(w, http.StatusNotFound, "extension artifact missing")
		return
	}
	_ = s.store.IncrementDownloads(id)
	s.dlTotal.Add(1)

	w.Header().Set("Content-Type", "application/octet-stream")
	w.Header().Set("Content-Disposition", fmt.Sprintf(`attachment; filename="%s-%s.slx"`, id, version))
	w.Header().Set("X-Slx-Sha256", ver.SHA256)
	w.Header().Set("X-Slx-Signature", ver.SignatureB64)
	w.Header().Set("Content-Length", strconv.Itoa(len(data)))
	w.WriteHeader(http.StatusOK)
	_, _ = w.Write(data)
}

func (s *Server) handleYank(w http.ResponseWriter, r *http.Request) {
	_, pub, err := s.authenticate(r)
	if err != nil {
		writeErr(w, http.StatusUnauthorized, err.Error())
		return
	}
	id := r.PathValue("id")
	version := r.PathValue("version")
	ext, err := s.store.GetExtension(id)
	if err != nil {
		writeErr(w, http.StatusNotFound, "extension not found")
		return
	}
	if ext.PublisherID != pub.ID {
		writeErr(w, http.StatusForbidden, "only the extension owner may yank versions")
		return
	}
	if err := s.store.YankVersion(id, version); err != nil {
		writeErr(w, http.StatusNotFound, err.Error())
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"yanked": true, "id": id, "version": version})
}

func (s *Server) handleUpdates(w http.ResponseWriter, r *http.Request) {
	var body struct {
		Installed map[string]string `json:"installed"`
	}
	if err := json.NewDecoder(io.LimitReader(r.Body, 1<<20)).Decode(&body); err != nil {
		writeErr(w, http.StatusBadRequest, "invalid JSON payload")
		return
	}
	updates, err := s.store.CheckUpdates(body.Installed)
	if err != nil {
		writeErr(w, http.StatusInternalServerError, err.Error())
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"updates": updates})
}

func writeJSON(w http.ResponseWriter, status int, v any) {
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(v)
}

func writeErr(w http.ResponseWriter, status int, msg string) {
	writeJSON(w, status, map[string]any{"error": msg})
}

func randomID(prefix string) string {
	b := make([]byte, 8)
	_, _ = rand.Read(b)
	return prefix + "_" + hex.EncodeToString(b)
}
