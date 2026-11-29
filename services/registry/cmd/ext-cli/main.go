package main

import (
	"bytes"
	"crypto/ed25519"
	"encoding/base64"
	"encoding/json"
	"flag"
	"fmt"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"strings"

	"github.com/strataui/slate/services/registry/internal/slx"
)

func main() {
	if len(os.Args) < 2 {
		usage()
		os.Exit(2)
	}
	cmd := os.Args[1]
	args := os.Args[2:]

	var err error
	switch cmd {
	case "init":
		err = cmdInit(args)
	case "package":
		err = cmdPackage(args)
	case "verify":
		err = cmdVerify(args)
	case "register":
		err = cmdRegister(args)
	case "login":
		err = cmdLogin(args)
	case "publish":
		err = cmdPublish(args)
	default:
		usage()
		os.Exit(2)
	}
	if err != nil {
		fmt.Fprintf(os.Stderr, "error: %v\n", err)
		os.Exit(1)
	}
}

func usage() {
	fmt.Println("strata ext-cli — Slate Extension Packaging & Publishing Tool")
	fmt.Println("Commands:")
	fmt.Println("  init     -dir <path> -id <publisher.name> -name <Title>")
	fmt.Println("  package  -dir <path> -out <bundle.slx>")
	fmt.Println("  verify   -file <bundle.slx> [-registry http://127.0.0.1:8080]")
	fmt.Println("  register -registry <url> -handle <h> -email <e> -password <p>")
	fmt.Println("  login    -registry <url> -handle <h> -password <p>")
	fmt.Println("  publish  -registry <url> -token <tok> (-file <bundle.slx> | -dir <path>)")
}

func cmdInit(args []string) error {
	fs := flag.NewFlagSet("init", flag.ExitOnError)
	dir := fs.String("dir", "./my-extension", "Output directory")
	id := fs.String("id", "dev.hello-ext", "Extension ID (publisher.name)")
	name := fs.String("name", "Hello Extension", "Display Name")
	_ = fs.Parse(args)

	if err := os.MkdirAll(*dir, 0o755); err != nil {
		return err
	}
	pub := strings.Split(*id, ".")[0]
	manifest := fmt.Sprintf(`{
  "id": %q,
  "name": %q,
  "version": "0.1.0",
  "publisher": %q,
  "description": "Custom Slate extension.",
  "runtime": "declarative",
  "categories": ["Other"],
  "capabilities": []
}
`, *id, *name, pub)
	if err := os.WriteFile(filepath.Join(*dir, "manifest.json"), []byte(manifest), 0o644); err != nil {
		return err
	}
	if err := os.WriteFile(filepath.Join(*dir, "README.md"), []byte("# "+*name+"\n\nCreated with ext-cli.\n"), 0o644); err != nil {
		return err
	}
	fmt.Printf("Scaffolded extension at %s\n", *dir)
	return nil
}

func cmdPackage(args []string) error {
	fs := flag.NewFlagSet("package", flag.ExitOnError)
	dir := fs.String("dir", ".", "Extension source directory")
	out := fs.String("out", "extension.slx", "Output .slx path")
	_ = fs.Parse(args)

	raw, err := slx.PackDirectory(*dir)
	if err != nil {
		return err
	}
	if err := os.WriteFile(*out, raw, 0o644); err != nil {
		return err
	}
	fmt.Printf("Packaged %s (%d bytes, sha256=%s)\n", *out, len(raw), slx.SHA256Hex(raw))
	return nil
}

func cmdVerify(args []string) error {
	fs := flag.NewFlagSet("verify", flag.ExitOnError)
	file := fs.String("file", "", "Path to .slx archive")
	registry := fs.String("registry", "", "Optional registry URL to verify Ed25519 signature")
	_ = fs.Parse(args)

	raw, err := os.ReadFile(*file)
	if err != nil {
		return err
	}
	pkg, err := slx.ParseAndValidate(raw)
	if err != nil {
		return err
	}
	fmt.Printf("Valid .slx: %s v%s (%s) sha256=%s\n", pkg.Manifest.ID, pkg.Manifest.Version, pkg.Manifest.Runtime, pkg.SHA256)

	if *registry != "" {
		resp, err := http.Get(strings.TrimRight(*registry, "/") + "/api/v1/public-key")
		if err != nil {
			return err
		}
		defer resp.Body.Close()
		var pk struct {
			PublicKeyB64 string `json:"public_key_b64"`
		}
		if err := json.NewDecoder(resp.Body).Decode(&pk); err != nil {
			return err
		}
		pkBytes, err := base64.StdEncoding.DecodeString(pk.PublicKeyB64)
		if err != nil {
			return err
		}
		if err := slx.VerifySignature(pkg, ed25519.PublicKey(pkBytes)); err != nil {
			return err
		}
		fmt.Println("Ed25519 signature verified against registry public key!")
	}
	return nil
}

func cmdRegister(args []string) error {
	fs := flag.NewFlagSet("register", flag.ExitOnError)
	registry := fs.String("registry", "http://127.0.0.1:8080", "Registry URL")
	handle := fs.String("handle", "", "Publisher handle")
	display := fs.String("display", "", "Display name")
	email := fs.String("email", "", "Email")
	password := fs.String("password", "", "Password")
	_ = fs.Parse(args)

	payload, _ := json.Marshal(map[string]string{
		"handle":       *handle,
		"display_name": *display,
		"email":        *email,
		"password":     *password,
	})
	resp, err := http.Post(strings.TrimRight(*registry, "/")+"/api/v1/auth/register", "application/json", bytes.NewReader(payload))
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	body, _ := io.ReadAll(resp.Body)
	if resp.StatusCode >= 400 {
		return fmt.Errorf("HTTP %d: %s", resp.StatusCode, string(body))
	}
	fmt.Println(string(body))
	return nil
}

func cmdLogin(args []string) error {
	fs := flag.NewFlagSet("login", flag.ExitOnError)
	registry := fs.String("registry", "http://127.0.0.1:8080", "Registry URL")
	handle := fs.String("handle", "", "Publisher handle")
	password := fs.String("password", "", "Password")
	_ = fs.Parse(args)

	payload, _ := json.Marshal(map[string]string{
		"handle":   *handle,
		"password": *password,
	})
	resp, err := http.Post(strings.TrimRight(*registry, "/")+"/api/v1/auth/login", "application/json", bytes.NewReader(payload))
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	body, _ := io.ReadAll(resp.Body)
	if resp.StatusCode >= 400 {
		return fmt.Errorf("HTTP %d: %s", resp.StatusCode, string(body))
	}
	fmt.Println(string(body))
	return nil
}

func cmdPublish(args []string) error {
	fs := flag.NewFlagSet("publish", flag.ExitOnError)
	registry := fs.String("registry", "http://127.0.0.1:8080", "Registry URL")
	token := fs.String("token", os.Getenv("STRATA_REGISTRY_TOKEN"), "Bearer token")
	file := fs.String("file", "", "Path to .slx file")
	dir := fs.String("dir", "", "Or directory to package & publish directly")
	_ = fs.Parse(args)

	var raw []byte
	var err error
	if *file != "" {
		raw, err = os.ReadFile(*file)
	} else if *dir != "" {
		raw, err = slx.PackDirectory(*dir)
	} else {
		return fmt.Errorf("specify either -file or -dir")
	}
	if err != nil {
		return err
	}

	req, err := http.NewRequest(http.MethodPost, strings.TrimRight(*registry, "/")+"/api/v1/extensions/publish", bytes.NewReader(raw))
	if err != nil {
		return err
	}
	req.Header.Set("Authorization", "Bearer "+*token)
	req.Header.Set("Content-Type", "application/octet-stream")

	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	body, _ := io.ReadAll(resp.Body)
	if resp.StatusCode >= 400 {
		return fmt.Errorf("publish failed HTTP %d: %s", resp.StatusCode, string(body))
	}
	fmt.Println(string(body))
	return nil
}
