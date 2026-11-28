/**
 * Product naming for the browser. The single web source (task P0.15); the Rust side is
 * `pf_core::wire::brand`. Keep the two in step. Nothing else in web/ or modules/ may spell
 * the product name.
 */

/** The product name as it appears inside a sentence. */
export const PRODUCT_NAME = 'the platform';

/** The product name at the start of a sentence or as a title. */
export const PRODUCT_TITLE = PRODUCT_NAME.charAt(0).toUpperCase() + PRODUCT_NAME.slice(1);

/** Short code prefix used for headers, storage keys and error codes. */
export const CODE_PREFIX = 'pf';

/** Prefix for localStorage and sessionStorage keys. */
export const STORAGE_PREFIX = `${CODE_PREFIX}.`;
