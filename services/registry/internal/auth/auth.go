package auth

import (
	"crypto/rand"
	"crypto/sha256"
	"crypto/subtle"
	"encoding/hex"
	"fmt"
	"net/http"
	"strings"
)

// HashPassword produces a salted stretched SHA-256 digest (`salt:hex`) using Go stdlib.
func HashPassword(password string) (string, error) {
	salt := make([]byte, 16)
	if _, err := rand.Read(salt); err != nil {
		return "", err
	}
	saltHex := hex.EncodeToString(salt)
	digest := stretch(saltHex, password)
	return saltHex + ":" + digest, nil
}

// VerifyPassword checks a plaintext password against a stored `salt:hex` digest in constant time.
func VerifyPassword(password, stored string) bool {
	parts := strings.SplitN(stored, ":", 2)
	if len(parts) != 2 {
		return false
	}
	candidate := stretch(parts[0], password)
	return subtle.ConstantTimeCompare([]byte(candidate), []byte(parts[1])) == 1
}

func stretch(saltHex, password string) string {
	acc := sha256.Sum256([]byte(saltHex + ":" + password))
	for i := 0; i < 10000; i++ {
		h := sha256.New()
		h.Write(acc[:])
		h.Write([]byte(saltHex))
		copy(acc[:], h.Sum(nil))
	}
	return hex.EncodeToString(acc[:])
}

// GenerateToken returns `(plaintextToken, sha256Hash)` with `stx_` prefix.
func GenerateToken() (string, string, error) {
	buf := make([]byte, 24)
	if _, err := rand.Read(buf); err != nil {
		return "", "", err
	}
	plain := "stx_" + hex.EncodeToString(buf)
	return plain, HashToken(plain), nil
}

// HashToken hashes a Bearer API token for storage lookup.
func HashToken(token string) string {
	sum := sha256.Sum256([]byte(strings.TrimSpace(token)))
	return hex.EncodeToString(sum[:])
}

// ExtractBearer extracts the raw token from an `Authorization: Bearer ...` header.
func ExtractBearer(r *http.Request) (string, error) {
	hdr := strings.TrimSpace(r.Header.Get("Authorization"))
	if hdr == "" {
		return "", fmt.Errorf("missing Authorization header")
	}
	parts := strings.SplitN(hdr, " ", 2)
	if len(parts) != 2 || !strings.EqualFold(parts[0], "Bearer") || strings.TrimSpace(parts[1]) == "" {
		return "", fmt.Errorf("invalid Authorization header format")
	}
	return strings.TrimSpace(parts[1]), nil
}
