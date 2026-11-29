package store

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"sync"
	"time"

	"github.com/strataui/slate/services/registry/internal/model"
)

var (
	ErrNotFound = errors.New("not found")
	ErrConflict = errors.New("already exists")
)

// Store defines the persistence contract for publishers, tokens, and extensions.
type Store interface {
	CreatePublisher(p model.Publisher) error
	GetPublisherByHandle(handle string) (model.Publisher, error)
	GetPublisherByID(id string) (model.Publisher, error)
	CreateToken(t model.APIToken) error
	LookupToken(tokenHash string) (model.APIToken, model.Publisher, error)

	PublishExtensionVersion(ext model.Extension, ver model.ExtensionVersion) error
	SearchExtensions(params model.SearchParams) ([]model.Extension, int, error)
	GetExtension(id string) (model.Extension, error)
	GetExtensionVersion(id, version string) (model.ExtensionVersion, error)
	IncrementDownloads(id string) error
	YankVersion(id, version string) error
	CheckUpdates(installed map[string]string) (map[string]model.ExtensionVersion, error)
	Stats() (extensions int, versions int, totalDownloads int64)
}

type snapshot struct {
	Publishers map[string]model.Publisher                   `json:"publishers"`
	Tokens     map[string]model.APIToken                    `json:"tokens"`
	Extensions map[string]model.Extension                   `json:"extensions"`
	Versions   map[string]map[string]model.ExtensionVersion `json:"versions"`
}

// FileStore is a thread-safe durable JSON-persisted catalog store with full-text search ranking.
type FileStore struct {
	mu   sync.RWMutex
	path string
	data snapshot
}

// NewFileStore opens or creates a persistent FileStore at `jsonPath` (or in-memory if `""`).
func NewFileStore(jsonPath string) (*FileStore, error) {
	fs := &FileStore{
		path: jsonPath,
		data: snapshot{
			Publishers: make(map[string]model.Publisher),
			Tokens:     make(map[string]model.APIToken),
			Extensions: make(map[string]model.Extension),
			Versions:   make(map[string]map[string]model.ExtensionVersion),
		},
	}
	if jsonPath != "" {
		if raw, err := os.ReadFile(jsonPath); err == nil && len(raw) > 0 {
			if err := json.Unmarshal(raw, &fs.data); err != nil {
				return nil, fmt.Errorf("corrupt store file %s: %w", jsonPath, err)
			}
			if fs.data.Publishers == nil {
				fs.data.Publishers = make(map[string]model.Publisher)
			}
			if fs.data.Tokens == nil {
				fs.data.Tokens = make(map[string]model.APIToken)
			}
			if fs.data.Extensions == nil {
				fs.data.Extensions = make(map[string]model.Extension)
			}
			if fs.data.Versions == nil {
				fs.data.Versions = make(map[string]map[string]model.ExtensionVersion)
			}
		}
	}
	return fs, nil
}

func (s *FileStore) persistLocked() error {
	if s.path == "" {
		return nil
	}
	if err := os.MkdirAll(filepath.Dir(s.path), 0o755); err != nil {
		return err
	}
	raw, err := json.MarshalIndent(s.data, "", "  ")
	if err != nil {
		return err
	}
	tmp := s.path + ".tmp"
	if err := os.WriteFile(tmp, raw, 0o644); err != nil {
		return err
	}
	return os.Rename(tmp, s.path)
}

func (s *FileStore) CreatePublisher(p model.Publisher) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	for _, existing := range s.data.Publishers {
		if strings.EqualFold(existing.Handle, p.Handle) || strings.EqualFold(existing.Email, p.Email) {
			return ErrConflict
		}
	}
	s.data.Publishers[p.ID] = p
	return s.persistLocked()
}

func (s *FileStore) GetPublisherByHandle(handle string) (model.Publisher, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	for _, p := range s.data.Publishers {
		if strings.EqualFold(p.Handle, handle) {
			return p, nil
		}
	}
	return model.Publisher{}, ErrNotFound
}

func (s *FileStore) GetPublisherByID(id string) (model.Publisher, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	p, ok := s.data.Publishers[id]
	if !ok {
		return model.Publisher{}, ErrNotFound
	}
	return p, nil
}

func (s *FileStore) CreateToken(t model.APIToken) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.data.Tokens[t.TokenHash] = t
	return s.persistLocked()
}

func (s *FileStore) LookupToken(tokenHash string) (model.APIToken, model.Publisher, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	tok, ok := s.data.Tokens[tokenHash]
	if !ok {
		return model.APIToken{}, model.Publisher{}, ErrNotFound
	}
	pub, ok := s.data.Publishers[tok.PublisherID]
	if !ok {
		return model.APIToken{}, model.Publisher{}, ErrNotFound
	}
	return tok, pub, nil
}

func (s *FileStore) PublishExtensionVersion(ext model.Extension, ver model.ExtensionVersion) error {
	s.mu.Lock()
	defer s.mu.Unlock()

	if existing, ok := s.data.Extensions[ext.ID]; ok {
		if existing.PublisherID != ext.PublisherID {
			return fmt.Errorf("extension %q is owned by another publisher", ext.ID)
		}
		if _, dup := s.data.Versions[ext.ID][ver.Version]; dup {
			return ErrConflict
		}
		ext.Downloads = existing.Downloads
		ext.CreatedAt = existing.CreatedAt
	} else {
		ext.CreatedAt = time.Now().UTC()
	}
	ext.UpdatedAt = time.Now().UTC()
	ext.LatestVersion = ver.Version
	ext.Readme = ver.Readme
	ext.SHA256 = ver.SHA256
	ext.SignatureB64 = ver.SignatureB64

	if s.data.Versions[ext.ID] == nil {
		s.data.Versions[ext.ID] = make(map[string]model.ExtensionVersion)
	}
	s.data.Versions[ext.ID][ver.Version] = ver
	s.data.Extensions[ext.ID] = ext
	return s.persistLocked()
}

func (s *FileStore) SearchExtensions(params model.SearchParams) ([]model.Extension, int, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()

	q := strings.ToLower(strings.TrimSpace(params.Query))
	cat := strings.ToLower(strings.TrimSpace(params.Category))

	type scored struct {
		ext   model.Extension
		score int
	}
	matches := make([]scored, 0, len(s.data.Extensions))

	for _, ext := range s.data.Extensions {
		// Category filter
		if cat != "" && cat != "all" {
			foundCat := false
			for _, c := range ext.Categories {
				if strings.EqualFold(c, cat) {
					foundCat = true
					break
				}
			}
			if !foundCat {
				continue
			}
		}

		// Full-text relevance score across id, name, publisher, description, categories, capabilities
		score := 0
		if q == "" {
			score = 1
		} else {
			tokens := strings.Fields(q)
			allHit := true
			for _, tok := range tokens {
				tokScore := 0
				if strings.Contains(strings.ToLower(ext.ID), tok) {
					tokScore += 10
				}
				if strings.Contains(strings.ToLower(ext.Name), tok) {
					tokScore += 12
				}
				if strings.Contains(strings.ToLower(ext.Publisher), tok) {
					tokScore += 6
				}
				if strings.Contains(strings.ToLower(ext.Description), tok) {
					tokScore += 4
				}
				for _, c := range ext.Categories {
					if strings.Contains(strings.ToLower(c), tok) {
						tokScore += 5
					}
				}
				if tokScore == 0 {
					allHit = false
					break
				}
				score += tokScore
			}
			if !allHit {
				continue
			}
		}

		matches = append(matches, scored{ext: ext, score: score})
	}

	sort.Slice(matches, func(i, j int) bool {
		switch params.Sort {
		case "updated":
			return matches[i].ext.UpdatedAt.After(matches[j].ext.UpdatedAt)
		case "name":
			return strings.ToLower(matches[i].ext.Name) < strings.ToLower(matches[j].ext.Name)
		default: // downloads / relevance
			if q != "" && matches[i].score != matches[j].score {
				return matches[i].score > matches[j].score
			}
			if matches[i].ext.Downloads != matches[j].ext.Downloads {
				return matches[i].ext.Downloads > matches[j].ext.Downloads
			}
			return matches[i].ext.ID < matches[j].ext.ID
		}
	})

	total := len(matches)
	start := params.Offset
	if start > total {
		start = total
	}
	limit := params.Limit
	if limit <= 0 || limit > 100 {
		limit = 50
	}
	end := start + limit
	if end > total {
		end = total
	}

	out := make([]model.Extension, 0, end-start)
	for _, m := range matches[start:end] {
		out = append(out, m.ext)
	}
	return out, total, nil
}

func (s *FileStore) GetExtension(id string) (model.Extension, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	ext, ok := s.data.Extensions[id]
	if !ok {
		return model.Extension{}, ErrNotFound
	}
	versMap := s.data.Versions[id]
	vers := make([]model.ExtensionVersion, 0, len(versMap))
	for _, v := range versMap {
		vers = append(vers, v)
	}
	sort.Slice(vers, func(i, j int) bool {
		return vers[i].PublishedAt.After(vers[j].PublishedAt)
	})
	ext.Versions = vers
	return ext, nil
}

func (s *FileStore) GetExtensionVersion(id, version string) (model.ExtensionVersion, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	versMap, ok := s.data.Versions[id]
	if !ok {
		return model.ExtensionVersion{}, ErrNotFound
	}
	v, ok := versMap[version]
	if !ok {
		return model.ExtensionVersion{}, ErrNotFound
	}
	return v, nil
}

func (s *FileStore) IncrementDownloads(id string) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	ext, ok := s.data.Extensions[id]
	if !ok {
		return ErrNotFound
	}
	ext.Downloads++
	s.data.Extensions[id] = ext
	return s.persistLocked()
}

func (s *FileStore) YankVersion(id, version string) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	versMap, ok := s.data.Versions[id]
	if !ok {
		return ErrNotFound
	}
	v, ok := versMap[version]
	if !ok {
		return ErrNotFound
	}
	v.Yanked = true
	versMap[version] = v
	return s.persistLocked()
}

func (s *FileStore) CheckUpdates(installed map[string]string) (map[string]model.ExtensionVersion, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	updates := make(map[string]model.ExtensionVersion)
	for extID, curVer := range installed {
		ext, ok := s.data.Extensions[extID]
		if !ok || ext.LatestVersion == curVer {
			continue
		}
		if latest, ok := s.data.Versions[extID][ext.LatestVersion]; ok && !latest.Yanked {
			updates[extID] = latest
		}
	}
	return updates, nil
}

func (s *FileStore) Stats() (int, int, int64) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	verCount := 0
	for _, vm := range s.data.Versions {
		verCount += len(vm)
	}
	var dl int64
	for _, ext := range s.data.Extensions {
		dl += ext.Downloads
	}
	return len(s.data.Extensions), verCount, dl
}
