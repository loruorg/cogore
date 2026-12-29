-- Redis leases route documents. SQL epochs reject writes from an old owner.
ALTER TABLE boards ADD COLUMN sync_epoch uuid;
