package model

import (
	"encoding/json"
	"time"
)

// Publisher represents an authenticated extension publisher account.
type Publisher struct {
	ID           string    `json:"id"`
	Handle       string    `json:"handle"`
	DisplayName  string    `json:"display_name"`
	Email        string    `json:"email"`
	PasswordHash string    `json:"password_hash,omitempty"`
	Verified     bool      `json:"verified"`
	CreatedAt    time.Time `json:"created_at"`
}

// APIToken represents a scoped Bearer token bound to a publisher.
type APIToken struct {
	ID          string    `json:"id"`
	PublisherID string    `json:"publisher_id"`
	Name        string    `json:"name"`
	TokenHash   string    `json:"token_hash"`
	Scopes      []string  `json:"scopes"`
	CreatedAt   time.Time `json:"created_at"`
}

// Manifest mirrors slate_plugin_api::PluginManifest for strict validation.
type Manifest struct {
	ID           string          `json:"id"`
	Name         string          `json:"name"`
	Version      string          `json:"version"`
	Publisher    string          `json:"publisher"`
	Description  string          `json:"description"`
	Runtime      string          `json:"runtime"`
	Entry        string          `json:"entry,omitempty"`
	Categories   []string        `json:"categories,omitempty"`
	Capabilities []string        `json:"capabilities,omitempty"`
	Contributes  json.RawMessage `json:"contributes,omitempty"`
}

// ExtensionVersion describes a single immutable published .slx release.
type ExtensionVersion struct {
	ExtensionID  string    `json:"extension_id"`
	Version      string    `json:"version"`
	SHA256       string    `json:"sha256"`
	SignatureB64 string    `json:"signature_b64"`
	SizeBytes    int64     `json:"size_bytes"`
	Readme       string    `json:"readme"`
	ManifestJSON string    `json:"manifest_json"`
	Yanked       bool      `json:"yanked"`
	PublishedAt  time.Time `json:"published_at"`
}

// Extension is the catalog record returned by Marketplace search and detail endpoints.
type Extension struct {
	ID            string             `json:"id"`
	PublisherID   string             `json:"publisher_id"`
	Publisher     string             `json:"publisher"`
	Name          string             `json:"name"`
	Description   string             `json:"description"`
	Runtime       string             `json:"runtime"`
	Categories    []string           `json:"categories"`
	Capabilities  []string           `json:"capabilities"`
	Downloads     int64              `json:"downloads"`
	LatestVersion string             `json:"latest_version"`
	Readme        string             `json:"readme"`
	SHA256        string             `json:"sha256"`
	SignatureB64  string             `json:"signature_b64"`
	Versions      []ExtensionVersion `json:"versions,omitempty"`
	CreatedAt     time.Time          `json:"created_at"`
	UpdatedAt     time.Time          `json:"updated_at"`
}

// SearchParams configures extension catalog search and sorting.
type SearchParams struct {
	Query    string
	Category string
	Sort     string // "downloads", "updated", "name"
	Limit    int
	Offset   int
}
