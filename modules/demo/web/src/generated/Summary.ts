// Hand-written mirror of `Summary` in the module's src/model.rs. It will be replaced by
// `cargo xtask gen-types` (ts-rs) output. Times are Unix ms.

export type Summary = {
	/** Samples recorded since the last reset. */
	total: number;
	last_at: number | null;
	/** Samples in the 60 seconds before the snapshot was taken. */
	last_minute: number;
};
