package api_test

import (
	"archive/zip"
	"bytes"
	"crypto/ed25519"
	"encoding/base64"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"strings"
	"testing"

	"github.com/strataui/slate/services/registry/internal/api"
	"github.com/strataui/slate/services/registry/internal/blob"
	"github.com/strataui/slate/services/registry/internal/slx"
	"github.com/strataui/slate/services/registry/internal/store"
)

func newTestServer(t *testing.T) (*httptest.Server, ed25519.PublicKey) {
	t.Helper()
	dir := t.TempDir()
	st, err := store.NewFileStore(filepath.Join(dir, "catalog.json"))
	if err != nil {
		t.Fatalf("NewFileStore: %v", err)
	}
	bl, err := blob.NewLocalFSStore(filepath.Join(dir, "blobs"))
	if err != nil {
		t.Fatalf("NewLocalFSStore: %v", err)
	}
	pub, priv, err := slx.LoadOrGenerateSigningKey(filepath.Join(dir, "signing.key"))
	if err != nil {
		t.Fatalf("LoadOrGenerateSigningKey: %v", err)
	}
	srv := api.NewServer(api.Config{
		Store:      st,
		Blobs:      bl,
		PubKey:     pub,
		PrivKey:    priv,
		RatePerMin: 6000,
		RateBurst:  200,
	})
	ts := httptest.NewServer(srv.Handler())
	t.Cleanup(ts.Close)
	return ts, pub
}

func TestFullRegistryLifecycle_AuthPublishVerifyDownloadYankUpdates(t *testing.T) {
	ts, pubKey := newTestServer(t)

	// 1. Public Key endpoint
	resp, err := http.Get(ts.URL + "/api/v1/public-key")
	if err != nil {
		t.Fatalf("GET public-key: %v", err)
	}
	var pkResp struct {
		PublicKeyB64 string `json:"public_key_b64"`
	}
	_ = json.NewDecoder(resp.Body).Decode(&pkResp)
	_ = resp.Body.Close()
	if pkResp.PublicKeyB64 != base64.StdEncoding.EncodeToString(pubKey) {
		t.Fatalf("public key mismatch")
	}

	// 2. Register publisher
	regBody := `{"handle":"strata","display_name":"Strata Official","email":"devs@strata.dev","password":"strong-password-123"}`
	resp, err = http.Post(ts.URL+"/api/v1/auth/register", "application/json", strings.NewReader(regBody))
	if err != nil || resp.StatusCode != http.StatusCreated {
		t.Fatalf("register failed: status=%v err=%v", resp.StatusCode, err)
	}
	var regOut struct {
		Token string `json:"token"`
	}
	_ = json.NewDecoder(resp.Body).Decode(&regOut)
	_ = resp.Body.Close()
	if !strings.HasPrefix(regOut.Token, "stx_") {
		t.Fatalf("unexpected token: %q", regOut.Token)
	}

	// 3. Build an unsigned .slx theme package and publish v1.0.0
	rawV1, err := slx.BuildZip(map[string][]byte{
		"manifest.json": []byte(`{
			"id": "strata.midnight-amber",
			"name": "Midnight Amber Theme",
			"version": "1.0.0",
			"publisher": "Strata Official",
			"description": "Warm obsidian and amber color theme for Slate.",
			"runtime": "declarative",
			"categories": ["Themes"],
			"capabilities": ["theme-provider"]
		}`),
		"README.md": []byte("# Midnight Amber\nCrisp amber theme."),
	})
	if err != nil {
		t.Fatalf("BuildZip: %v", err)
	}

	req, _ := http.NewRequest(http.MethodPost, ts.URL+"/api/v1/extensions/publish", bytes.NewReader(rawV1))
	req.Header.Set("Authorization", "Bearer "+regOut.Token)
	req.Header.Set("Content-Type", "application/octet-stream")
	resp, err = http.DefaultClient.Do(req)
	if err != nil || resp.StatusCode != http.StatusCreated {
		b, _ := io.ReadAll(resp.Body)
		t.Fatalf("publish v1 failed: status=%d body=%s err=%v", resp.StatusCode, string(b), err)
	}
	var pubV1 struct {
		SHA256       string `json:"sha256"`
		SignatureB64 string `json:"signature_b64"`
	}
	_ = json.NewDecoder(resp.Body).Decode(&pubV1)
	_ = resp.Body.Close()

	// 4. Search & category filter
	resp, err = http.Get(ts.URL + "/api/v1/extensions?q=amber&category=Themes")
	if err != nil || resp.StatusCode != http.StatusOK {
		t.Fatalf("search failed: %v", err)
	}
	var searchOut struct {
		Total      int `json:"total"`
		Extensions []struct {
			ID string `json:"id"`
		} `json:"extensions"`
	}
	_ = json.NewDecoder(resp.Body).Decode(&searchOut)
	_ = resp.Body.Close()
	if searchOut.Total != 1 || searchOut.Extensions[0].ID != "strata.midnight-amber" {
		t.Fatalf("unexpected search results: %+v", searchOut)
	}

	// 5. Download & verify BOTH SHA-256 and Ed25519 signature!
	resp, err = http.Get(ts.URL + "/api/v1/extensions/strata.midnight-amber/1.0.0/download")
	if err != nil || resp.StatusCode != http.StatusOK {
		t.Fatalf("download failed: %v", err)
	}
	dlBytes, _ := io.ReadAll(resp.Body)
	hdrSha := resp.Header.Get("X-Slx-Sha256")
	_ = resp.Body.Close()

	if slx.SHA256Hex(dlBytes) != pubV1.SHA256 || hdrSha != pubV1.SHA256 {
		t.Fatalf("SHA-256 mismatch on downloaded .slx")
	}
	dlPkg, err := slx.ParseAndValidate(dlBytes)
	if err != nil {
		t.Fatalf("ParseAndValidate downloaded .slx: %v", err)
	}
	if err := slx.VerifySignature(dlPkg, pubKey); err != nil {
		t.Fatalf("Ed25519 signature verification failed: %v", err)
	}

	// 6. Reject zip-slip malicious archive on publish!
	var evilBuf bytes.Buffer
	zw := zip.NewWriter(&evilBuf)
	w, _ := zw.Create("../escape.txt")
	_, _ = w.Write([]byte("evil"))
	_ = zw.Close()

	evilReq, _ := http.NewRequest(http.MethodPost, ts.URL+"/api/v1/extensions/publish", bytes.NewReader(evilBuf.Bytes()))
	evilReq.Header.Set("Authorization", "Bearer "+regOut.Token)
	resp, err = http.DefaultClient.Do(evilReq)
	if err != nil || resp.StatusCode != http.StatusBadRequest {
		t.Fatalf("expected 400 on zip-slip archive, got %d", resp.StatusCode)
	}
	_ = resp.Body.Close()

	// 7. Publish v1.1.0 and verify batch updates check + yank v1.0.0
	rawV2, _ := slx.BuildZip(map[string][]byte{
		"manifest.json": []byte(`{
			"id": "strata.midnight-amber",
			"name": "Midnight Amber Theme",
			"version": "1.1.0",
			"publisher": "Strata Official",
			"description": "Updated amber theme.",
			"runtime": "declarative",
			"categories": ["Themes"]
		}`),
	})
	req2, _ := http.NewRequest(http.MethodPost, ts.URL+"/api/v1/extensions/publish", bytes.NewReader(rawV2))
	req2.Header.Set("Authorization", "Bearer "+regOut.Token)
	resp, _ = http.DefaultClient.Do(req2)
	if resp.StatusCode != http.StatusCreated {
		t.Fatalf("publish v1.1.0 failed: %d", resp.StatusCode)
	}
	_ = resp.Body.Close()

	resp, _ = http.Post(ts.URL+"/api/v1/extensions/updates", "application/json", strings.NewReader(`{"installed":{"strata.midnight-amber":"1.0.0"}}`))
	var updOut struct {
		Updates map[string]struct {
			Version string `json:"version"`
		} `json:"updates"`
	}
	_ = json.NewDecoder(resp.Body).Decode(&updOut)
	_ = resp.Body.Close()
	if updOut.Updates["strata.midnight-amber"].Version != "1.1.0" {
		t.Fatalf("expected update to 1.1.0, got %+v", updOut)
	}

	yankReq, _ := http.NewRequest(http.MethodPost, ts.URL+"/api/v1/extensions/strata.midnight-amber/1.0.0/yank", nil)
	yankReq.Header.Set("Authorization", "Bearer "+regOut.Token)
	resp, _ = http.DefaultClient.Do(yankReq)
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("yank failed: %d", resp.StatusCode)
	}
	_ = resp.Body.Close()

	// 8. Prometheus metrics endpoint
	resp, _ = http.Get(ts.URL + "/metrics")
	mBytes, _ := io.ReadAll(resp.Body)
	_ = resp.Body.Close()
	if !strings.Contains(string(mBytes), "strata_registry_publishes_total 2") {
		t.Fatalf("expected publish counter in /metrics, got:\n%s", string(mBytes))
	}
}
