-- Soft revocation: a revoked device keeps its row (and ID) but is hidden from listings.
ALTER TABLE devices ADD COLUMN IF NOT EXISTS revoked_at TIMESTAMPTZ;
