package main

import (
	"context"
	"encoding/base64"
	"flag"
	"log/slog"
	"net/http"
	"os"
	"os/signal"
	"path/filepath"
	"strconv"
	"syscall"
	"time"

	"github.com/strataui/slate/services/registry/internal/api"
	"github.com/strataui/slate/services/registry/internal/blob"
	"github.com/strataui/slate/services/registry/internal/slx"
	"github.com/strataui/slate/services/registry/internal/store"
)

func main() {
	addr := flag.String("addr", envOr("STRATA_REGISTRY_ADDR", ":8080"), "HTTP listen address")
	dataDir := flag.String("data-dir", envOr("STRATA_REGISTRY_DATA_DIR", "./data"), "Persistent data directory")
	rateLimit := flag.Int("rate-limit", envIntOr("STRATA_REGISTRY_RATE_LIMIT", 600), "Requests per minute per IP")
	openAPI := flag.String("openapi", envOr("STRATA_REGISTRY_OPENAPI", "./openapi.yaml"), "Path to openapi.yaml")
	flag.Parse()

	logger := slog.New(slog.NewTextHandler(os.Stdout, &slog.HandlerOptions{Level: slog.LevelInfo}))

	if err := os.MkdirAll(*dataDir, 0o755); err != nil {
		logger.Error("failed creating data dir", "err", err)
		os.Exit(1)
	}

	catalogStore, err := store.NewFileStore(filepath.Join(*dataDir, "catalog.json"))
	if err != nil {
		logger.Error("failed opening catalog store", "err", err)
		os.Exit(1)
	}
	blobStore, err := blob.NewLocalFSStore(filepath.Join(*dataDir, "blobs"))
	if err != nil {
		logger.Error("failed opening blob store", "err", err)
		os.Exit(1)
	}
	pubKey, privKey, err := slx.LoadOrGenerateSigningKey(filepath.Join(*dataDir, "ed25519.key"))
	if err != nil {
		logger.Error("failed loading signing key", "err", err)
		os.Exit(1)
	}

	srv := api.NewServer(api.Config{
		Store:       catalogStore,
		Blobs:       blobStore,
		PubKey:      pubKey,
		PrivKey:     privKey,
		RatePerMin:  *rateLimit,
		RateBurst:   max(30, *rateLimit/4),
		Logger:      logger,
		OpenAPIPath: *openAPI,
	})

	httpServer := &http.Server{
		Addr:              *addr,
		Handler:           srv.Handler(),
		ReadHeaderTimeout: 10 * time.Second,
		ReadTimeout:       60 * time.Second,
		WriteTimeout:      60 * time.Second,
		IdleTimeout:       120 * time.Second,
	}

	errCh := make(chan error, 1)
	go func() {
		logger.Info("Strata Extension Registry listening",
			"addr", *addr,
			"data_dir", *dataDir,
			"public_key_b64", base64.StdEncoding.EncodeToString(pubKey),
		)
		if err := httpServer.ListenAndServe(); err != nil && err != http.ErrServerClosed {
			errCh <- err
		}
	}()

	sigCh := make(chan os.Signal, 1)
	signal.Notify(sigCh, syscall.SIGINT, syscall.SIGTERM)

	select {
	case err := <-errCh:
		logger.Error("server error", "err", err)
		os.Exit(1)
	case sig := <-sigCh:
		logger.Info("shutting down gracefully", "signal", sig.String())
		ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
		defer cancel()
		_ = httpServer.Shutdown(ctx)
	}
}

func envOr(key, fallback string) string {
	if v := os.Getenv(key); v != "" {
		return v
	}
	return fallback
}

func envIntOr(key string, fallback int) int {
	if v := os.Getenv(key); v != "" {
		if n, err := strconv.Atoi(v); err == nil {
			return n
		}
	}
	return fallback
}
