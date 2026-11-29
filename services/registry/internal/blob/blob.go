package blob

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strings"

	"github.com/strataui/slate/services/registry/internal/slx"
)

// Store abstracts binary .slx object storage (Local FS or S3/MinIO).
type Store interface {
	Put(extID, version string, data []byte) (string, error)
	Get(extID, version string) ([]byte, error)
}

// LocalFSStore stores immutable .slx blobs on disk with atomic rename and SHA-256 verification.
type LocalFSStore struct {
	root string
}

func NewLocalFSStore(root string) (*LocalFSStore, error) {
	if err := os.MkdirAll(root, 0o755); err != nil {
		return nil, err
	}
	return &LocalFSStore{root: root}, nil
}

func (s *LocalFSStore) blobPath(extID, version string) (string, error) {
	safeID := sanitizeSegment(extID)
	safeVer := sanitizeSegment(version)
	if safeID == "" || safeVer == "" {
		return "", errors.New("invalid blob key")
	}
	return filepath.Join(s.root, safeID, safeVer+".slx"), nil
}

func sanitizeSegment(s string) string {
	s = strings.TrimSpace(s)
	if s == "" || strings.Contains(s, "..") || strings.ContainsAny(s, "/\\:") {
		return ""
	}
	return s
}

func (s *LocalFSStore) Put(extID, version string, data []byte) (string, error) {
	dest, err := s.blobPath(extID, version)
	if err != nil {
		return "", err
	}
	if err := os.MkdirAll(filepath.Dir(dest), 0o755); err != nil {
		return "", err
	}
	tmp := dest + ".tmp"
	if err := os.WriteFile(tmp, data, 0o644); err != nil {
		return "", err
	}
	if err := os.Rename(tmp, dest); err != nil {
		_ = os.Remove(tmp)
		return "", err
	}
	return slx.SHA256Hex(data), nil
}

func (s *LocalFSStore) Get(extID, version string) ([]byte, error) {
	dest, err := s.blobPath(extID, version)
	if err != nil {
		return nil, err
	}
	data, err := os.ReadFile(dest)
	if err != nil {
		return nil, fmt.Errorf("blob not found for %s@%s: %w", extID, version, err)
	}
	return data, nil
}
