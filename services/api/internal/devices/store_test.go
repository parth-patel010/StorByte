package devices

import (
	"context"
	"errors"
	"os"
	"testing"

	"github.com/parth-patel010/StorByte/services/api/internal/db"
)

// TestPostgresStore runs the real migrations and queries. It is opt-in so that
// `go test ./...` keeps working without PostgreSQL.
func TestPostgresStore(t *testing.T) {
	url := os.Getenv("STORBYTE_TEST_DATABASE_URL")
	if url == "" {
		t.Skip("set STORBYTE_TEST_DATABASE_URL to run PostgreSQL persistence tests")
	}
	ctx := context.Background()
	pool, err := db.Connect(ctx, url)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(pool.Close)

	t.Setenv("STROEX_MIGRATIONS_DIR", "../../migrations")
	if err := db.Migrate(ctx, pool); err != nil {
		t.Fatalf("migrate: %v", err)
	}
	if err := db.Migrate(ctx, pool); err != nil {
		t.Fatalf("second migrate must be a no-op: %v", err)
	}

	newUser := func() string {
		var id string
		if err := pool.QueryRow(ctx,
			`INSERT INTO users (email) VALUES (gen_random_uuid()::text || '@test.invalid') RETURNING id::text`,
		).Scan(&id); err != nil {
			t.Fatal(err)
		}
		t.Cleanup(func() { _, _ = pool.Exec(ctx, `DELETE FROM users WHERE id = $1`, id) })
		return id
	}
	alice, bob := newUser(), newUser()
	s := NewPostgresStore(pool)

	count := func(user string) int {
		t.Helper()
		list, err := s.List(ctx, user)
		if err != nil {
			t.Fatal(err)
		}
		return len(list)
	}

	d, err := s.Register(ctx, alice, "Work PC", "windows")
	if err != nil {
		t.Fatal(err)
	}
	if d.ID == "" || d.CreatedAt.IsZero() || d.LastSeenAt == nil {
		t.Fatalf("incomplete device: %+v", d)
	}
	if count(alice) != 1 || count(bob) != 0 {
		t.Fatal("listing is not scoped to the owner")
	}

	if err := s.Revoke(ctx, bob, d.ID); !errors.Is(err, ErrNotFound) {
		t.Fatalf("foreign revoke: got %v, want ErrNotFound", err)
	}
	if count(alice) != 1 {
		t.Fatal("foreign revoke changed the owner's device")
	}

	if err := s.Revoke(ctx, alice, d.ID); err != nil {
		t.Fatal(err)
	}
	if count(alice) != 0 {
		t.Fatal("revoked device is still listed")
	}
	var first, second string
	const q = `SELECT revoked_at::text FROM devices WHERE id = $1`
	if err := pool.QueryRow(ctx, q, d.ID).Scan(&first); err != nil {
		t.Fatal(err)
	}
	if err := s.Revoke(ctx, alice, d.ID); err != nil {
		t.Fatalf("repeated revoke must succeed: %v", err)
	}
	if err := pool.QueryRow(ctx, q, d.ID).Scan(&second); err != nil || first != second {
		t.Fatalf("repeated revoke changed revoked_at: %q -> %q (%v)", first, second, err)
	}

	if err := s.Revoke(ctx, alice, "00000000-0000-0000-0000-000000000000"); !errors.Is(err, ErrNotFound) {
		t.Fatalf("unknown revoke: got %v, want ErrNotFound", err)
	}
	if _, err := s.Register(ctx, "00000000-0000-0000-0000-000000000000", "PC", "windows"); !errors.Is(err, ErrUnknownUser) {
		t.Fatalf("unknown user: got %v, want ErrUnknownUser", err)
	}
}
