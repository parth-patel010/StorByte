// Package devices persists control-plane device records. Every operation is
// scoped to the owning user; no file content or Drive metadata is stored.
package devices

import (
	"context"
	"errors"
	"time"

	"github.com/jackc/pgx/v5/pgconn"
	"github.com/jackc/pgx/v5/pgxpool"
)

var (
	// ErrNotFound means no device with that ID belongs to the user.
	ErrNotFound = errors.New("device not found")
	// ErrUnknownUser means the authenticated user has no row in users.
	ErrUnknownUser = errors.New("unknown user")
)

// Device is the public representation of a registered desktop device.
type Device struct {
	ID         string     `json:"id"`
	Name       string     `json:"name"`
	Platform   string     `json:"platform"`
	CreatedAt  time.Time  `json:"createdAt"`
	LastSeenAt *time.Time `json:"lastSeenAt"`
}

// Store is the persistence contract used by the HTTP handlers.
type Store interface {
	Register(ctx context.Context, userID, name, platform string) (Device, error)
	List(ctx context.Context, userID string) ([]Device, error)
	Revoke(ctx context.Context, userID, deviceID string) error
}

// PostgresStore implements Store on top of the devices table.
type PostgresStore struct {
	pool *pgxpool.Pool
}

func NewPostgresStore(pool *pgxpool.Pool) *PostgresStore {
	return &PostgresStore{pool: pool}
}

func (s *PostgresStore) Register(ctx context.Context, userID, name, platform string) (Device, error) {
	var d Device
	err := s.pool.QueryRow(ctx, `
		INSERT INTO devices (user_id, name, platform, last_seen_at)
		VALUES ($1, $2, $3, NOW())
		RETURNING id::text, name, platform, created_at, last_seen_at`,
		userID, name, platform,
	).Scan(&d.ID, &d.Name, &d.Platform, &d.CreatedAt, &d.LastSeenAt)
	var pgErr *pgconn.PgError
	if errors.As(err, &pgErr) && pgErr.Code == "23503" { // foreign_key_violation
		return Device{}, ErrUnknownUser
	}
	if err != nil {
		return Device{}, err
	}
	d.normalize()
	return d, nil
}

func (s *PostgresStore) List(ctx context.Context, userID string) ([]Device, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT id::text, name, platform, created_at, last_seen_at
		FROM devices
		WHERE user_id = $1 AND revoked_at IS NULL
		ORDER BY created_at, id`, userID)
	if err != nil {
		return nil, err
	}
	defer rows.Close()

	list := []Device{} // encode as [], never null
	for rows.Next() {
		var d Device
		if err := rows.Scan(&d.ID, &d.Name, &d.Platform, &d.CreatedAt, &d.LastSeenAt); err != nil {
			return nil, err
		}
		d.normalize()
		list = append(list, d)
	}
	return list, rows.Err()
}

// Revoke is idempotent for the owner: revoking twice succeeds and keeps the
// original revocation time. Missing and foreign devices both return ErrNotFound.
func (s *PostgresStore) Revoke(ctx context.Context, userID, deviceID string) error {
	tag, err := s.pool.Exec(ctx, `
		UPDATE devices SET revoked_at = COALESCE(revoked_at, NOW())
		WHERE id = $1 AND user_id = $2`, deviceID, userID)
	if err != nil {
		return err
	}
	if tag.RowsAffected() == 0 {
		return ErrNotFound
	}
	return nil
}

func (d *Device) normalize() {
	d.CreatedAt = d.CreatedAt.UTC()
	if d.LastSeenAt != nil {
		t := d.LastSeenAt.UTC()
		d.LastSeenAt = &t
	}
}
