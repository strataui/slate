package slx

import (
	"archive/zip"
	"bytes"
	"crypto/ed25519"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"path"
	"path/filepath"
	"sort"
	"strings"

	"github.com/strataui/slate/services/registry/internal/model"
)

const (
	MaxEntries    = 512
	MaxEntryBytes = 32 * 1024 * 1024
	MaxArchive    = 64 * 1024 * 1024
)

// Package represents a validated in-memory .slx extension bundle.
type Package struct {
	Manifest     model.Manifest
	ManifestJSON []byte
	Files        map[string][]byte
	Readme       string
	SHA256       string
	SignatureB64 string
	RawBytes     []byte
}

// SHA256Hex computes lowercase hex SHA-256 of data.
func SHA256Hex(data []byte) string {
	sum := sha256.Sum256(data)
	return hex.EncodeToString(sum[:])
}

// ValidateSafePath rejects absolute paths, backslashes, NUL bytes, and `..` zip-slip traversal.
func ValidateSafePath(raw string) error {
	if raw == "" || strings.HasPrefix(raw, "/") || strings.HasPrefix(raw, "\\") || strings.ContainsRune(raw, 0) {
		return fmt.Errorf("unsafe archive entry path rejected: %q", raw)
	}
	if strings.Contains(raw, "\\") {
		return fmt.Errorf("backslash path rejected: %q", raw)
	}
	cleaned := path.Clean(raw)
	if cleaned == "." || cleaned == ".." || strings.HasPrefix(cleaned, "../") || strings.Contains(cleaned, "/../") {
		return fmt.Errorf("path traversal rejected: %q", raw)
	}
	for _, seg := range strings.Split(raw, "/") {
		if seg == ".." || seg == "." || seg == "" {
			return fmt.Errorf("invalid path segment in %q", raw)
		}
	}
	return nil
}

// ParseAndValidate parses a raw .slx ZIP archive and enforces security & manifest invariants.
func ParseAndValidate(raw []byte) (*Package, error) {
	if len(raw) == 0 || len(raw) > MaxArchive {
		return nil, fmt.Errorf("archive size %d out of bounds", len(raw))
	}
	zr, err := zip.NewReader(bytes.NewReader(raw), int64(len(raw)))
	if err != nil {
		return nil, fmt.Errorf("invalid .slx ZIP archive: %w", err)
	}
	if len(zr.File) > MaxEntries {
		return nil, fmt.Errorf("too many archive entries (%d > %d)", len(zr.File), MaxEntries)
	}

	files := make(map[string][]byte, len(zr.File))
	for _, f := range zr.File {
		if f.FileInfo().IsDir() {
			continue
		}
		if err := ValidateSafePath(f.Name); err != nil {
			return nil, err
		}
		if f.UncompressedSize64 > MaxEntryBytes {
			return nil, fmt.Errorf("entry %q exceeds size limit", f.Name)
		}
		rc, err := f.Open()
		if err != nil {
			return nil, fmt.Errorf("open entry %q: %w", f.Name, err)
		}
		limited := io.LimitReader(rc, MaxEntryBytes+1)
		data, err := io.ReadAll(limited)
		_ = rc.Close()
		if err != nil {
			return nil, fmt.Errorf("read entry %q: %w", f.Name, err)
		}
		if len(data) > MaxEntryBytes {
			return nil, fmt.Errorf("entry %q decompressed size exceeds limit", f.Name)
		}
		files[f.Name] = data
	}

	manifestBytes, ok := files["manifest.json"]
	if !ok {
		return nil, errors.New(".slx bundle missing required manifest.json")
	}

	var manifest model.Manifest
	if err := json.Unmarshal(manifestBytes, &manifest); err != nil {
		return nil, fmt.Errorf("invalid manifest.json: %w", err)
	}
	if strings.TrimSpace(manifest.ID) == "" || !strings.Contains(manifest.ID, ".") {
		return nil, errors.New("manifest.id must be in 'publisher.name' format")
	}
	if strings.TrimSpace(manifest.Name) == "" {
		return nil, errors.New("manifest.name is required")
	}
	if strings.TrimSpace(manifest.Version) == "" {
		return nil, errors.New("manifest.version is required")
	}
	if strings.TrimSpace(manifest.Publisher) == "" {
		return nil, errors.New("manifest.publisher is required")
	}

	if manifest.Runtime == "wasm" {
		entry := manifest.Entry
		if entry == "" {
			entry = "plugin.wasm"
		}
		wasmBytes, ok := files[entry]
		if !ok {
			return nil, fmt.Errorf("wasm plugin missing entry %q", entry)
		}
		if len(wasmBytes) < 4 || !bytes.Equal(wasmBytes[:4], []byte{0x00, 'a', 's', 'm'}) {
			return nil, fmt.Errorf("entry %q is not a valid WebAssembly binary", entry)
		}
	}

	readme := manifest.Description
	if rb, ok := files["README.md"]; ok {
		readme = string(rb)
	}

	sig := ""
	if sb, ok := files["SIGNATURE"]; ok {
		sig = strings.TrimSpace(string(sb))
	}

	return &Package{
		Manifest:     manifest,
		ManifestJSON: manifestBytes,
		Files:        files,
		Readme:       readme,
		SHA256:       SHA256Hex(raw),
		SignatureB64: sig,
		RawBytes:     raw,
	}, nil
}

// CanonicalPayload produces the deterministic sorted `<path>:<sha256>\n` byte sequence
// matching Rust's `slate_plugin_host::slx::canonical_payload_from_map` byte-for-byte.
func CanonicalPayload(files map[string][]byte) []byte {
	keys := make([]string, 0, len(files))
	for k := range files {
		if k == "SIGNATURE" {
			continue
		}
		keys = append(keys, k)
	}
	sort.Strings(keys)

	var sb strings.Builder
	for _, k := range keys {
		sb.WriteString(k)
		sb.WriteByte(':')
		sb.WriteString(SHA256Hex(files[k]))
		sb.WriteByte('\n')
	}
	return []byte(sb.String())
}

// SignAndRepackage validates, signs with Ed25519, writes SIGNATURE, and builds a canonical .slx archive.
func SignAndRepackage(raw []byte, privKey ed25519.PrivateKey) (*Package, error) {
	pkg, err := ParseAndValidate(raw)
	if err != nil {
		return nil, err
	}

	payload := CanonicalPayload(pkg.Files)
	sig := ed25519.Sign(privKey, payload)
	sigB64 := base64.StdEncoding.EncodeToString(sig)

	filesCopy := make(map[string][]byte, len(pkg.Files)+1)
	for k, v := range pkg.Files {
		filesCopy[k] = v
	}
	filesCopy["SIGNATURE"] = []byte(sigB64)

	signedBytes, err := BuildZip(filesCopy)
	if err != nil {
		return nil, err
	}
	return ParseAndValidate(signedBytes)
}

// VerifySignature verifies the package's embedded SIGNATURE against a 32-byte Ed25519 public key.
func VerifySignature(pkg *Package, pubKey ed25519.PublicKey) error {
	if pkg.SignatureB64 == "" {
		return errors.New("bundle does not contain a SIGNATURE file")
	}
	sigBytes, err := base64.StdEncoding.DecodeString(strings.TrimSpace(pkg.SignatureB64))
	if err != nil || len(sigBytes) != ed25519.SignatureSize {
		return errors.New("invalid base64 Ed25519 signature")
	}
	payload := CanonicalPayload(pkg.Files)
	if !ed25519.Verify(pubKey, payload, sigBytes) {
		return errors.New("Ed25519 signature verification failed")
	}
	return nil
}

// BuildZip creates a deterministic ZIP archive from relative path -> bytes.
func BuildZip(files map[string][]byte) ([]byte, error) {
	keys := make([]string, 0, len(files))
	for k := range files {
		if err := ValidateSafePath(k); err != nil {
			return nil, err
		}
		keys = append(keys, k)
	}
	sort.Strings(keys)

	var buf bytes.Buffer
	zw := zip.NewWriter(&buf)
	for _, k := range keys {
		w, err := zw.Create(k)
		if err != nil {
			_ = zw.Close()
			return nil, err
		}
		if _, err := w.Write(files[k]); err != nil {
			_ = zw.Close()
			return nil, err
		}
	}
	if err := zw.Close(); err != nil {
		return nil, err
	}
	return buf.Bytes(), nil
}

// PackDirectory packs an extension source directory into an unsigned .slx byte slice.
func PackDirectory(dir string) ([]byte, error) {
	files := make(map[string][]byte)
	err := filepath.WalkDir(dir, func(p string, d os.DirEntry, walkErr error) error {
		if walkErr != nil {
			return walkErr
		}
		if d.IsDir() {
			name := d.Name()
			if name == ".git" || name == "target" || name == "node_modules" {
				return filepath.SkipDir
			}
			return nil
		}
		rel, err := filepath.Rel(dir, p)
		if err != nil {
			return err
		}
		rel = filepath.ToSlash(rel)
		// Skip Rust source files if packaging a prebuilt WASM extension directory.
		if strings.HasPrefix(rel, "src/") || rel == "Cargo.toml" || rel == "Cargo.lock" {
			return nil
		}
		data, err := os.ReadFile(p)
		if err != nil {
			return err
		}
		files[rel] = data
		return nil
	})
	if err != nil {
		return nil, err
	}
	raw, err := BuildZip(files)
	if err != nil {
		return nil, err
	}
	if _, err := ParseAndValidate(raw); err != nil {
		return nil, err
	}
	return raw, nil
}

// LoadOrGenerateSigningKey loads an Ed25519 private key from keyPath or generates and persists a new one.
func LoadOrGenerateSigningKey(keyPath string) (ed25519.PublicKey, ed25519.PrivateKey, error) {
	if raw, err := os.ReadFile(keyPath); err == nil {
		decoded, decErr := base64.StdEncoding.DecodeString(strings.TrimSpace(string(raw)))
		if decErr == nil && len(decoded) == ed25519.PrivateKeySize {
			priv := ed25519.PrivateKey(decoded)
			pub := priv.Public().(ed25519.PublicKey)
			return pub, priv, nil
		}
	}
	pub, priv, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		return nil, nil, err
	}
	if keyPath != "" {
		if err := os.MkdirAll(filepath.Dir(keyPath), 0o755); err != nil {
			return nil, nil, err
		}
		encoded := base64.StdEncoding.EncodeToString(priv)
		if err := os.WriteFile(keyPath, []byte(encoded+"\n"), 0o600); err != nil {
			return nil, nil, err
		}
	}
	return pub, priv, nil
}
