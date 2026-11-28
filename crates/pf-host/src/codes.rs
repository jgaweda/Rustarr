//! Host error catalogue (ARCH 17.1). One code per failure site; numbers never reused.
pf_core::define_errors! {
    HOST_CFG_BIND = ("HOST-CFG-001", "PF_BIND is not a valid address", "Use host:port, for example 0.0.0.0:8484.", Critical, 500);
    HOST_CFG_SECRET = ("HOST-CFG-002", "PF_SECRET_KEY is invalid", "It must be base64 of 32 bytes. Unset it to use the key file.", Critical, 500);
    HOST_FS_DATA_DIR = ("HOST-FS-001", "Could not create the data directory", "Check PF_DATA_DIR exists and is writable by the container user.", Critical, 500);
    HOST_FS_KEY = ("HOST-FS-002", "Could not read or create the secret key file", "Check permissions on PF_DATA_DIR/secret.key.", Critical, 500);
    HOST_DB_OPEN = ("HOST-DB-001", "Could not open the host database", "Check PF_DATA_DIR is writable and the disk is not full.", Critical, 500);
    HOST_DB_MIGRATE = ("HOST-DB-002", "A host database migration failed", "The database was left at the last good version. Report the code.", Critical, 500);
    HOST_DB_QUERY = ("HOST-DB-003", "A host database query failed", "Check the host logs; the disk may be full or the database locked.", Error, 500);
    HOST_DB_NEWER = ("HOST-DB-004", "The host database is from a newer version", "Run the newer host image, or restore the pre-update snapshot.", Critical, 500);
    HOST_AUTH_HASH = ("HOST-AUTH-001", "Could not hash the password", "This is a bug. Report the code.", Error, 500);
    HOST_MOD_UNKNOWN = ("HOST-MOD-001", "Module not in the catalog", "Check the module id, and that PF_MODULE_SOURCE points at the right catalog.", Warn, 404);
    HOST_MOD_SOURCE = ("HOST-MOD-002", "Could not read the module catalog", "Check PF_MODULE_SOURCE. Only file:// sources are supported in this build.", Error, 502);
    HOST_MOD_UNSIGNED = ("HOST-MOD-003", "The catalog is not signed", "Use a signed catalog. For local development only, set PF_ALLOW_UNSIGNED=1.", Critical, 400);
    HOST_MOD_HOST_API = ("HOST-MOD-004", "Module needs a different host version", "Update the host, or install a module version made for this host.", Error, 409);
    HOST_MOD_PLATFORM = ("HOST-MOD-005", "No pack for this platform", "The catalog has no build of this module for this machine's architecture.", Error, 409);
    HOST_MOD_DEPENDS = ("HOST-MOD-006", "A required module is not running", "Enable the modules this one depends on first.", Warn, 409);
    HOST_MOD_DOWNLOAD = ("HOST-MOD-007", "Could not fetch the module pack", "Check the catalog location and free disk space.", Error, 502);
    HOST_MOD_MISMATCH = ("HOST-MOD-008", "The pack does not match its catalog entry", "The pack's module.json disagrees with the catalog. Report it to the pack author.", Critical, 400);
    HOST_MOD_SPAWN = ("HOST-MOD-009", "Could not start the module process", "Check the module logs. The binary may be built for another platform.", Error, 500);
    HOST_MOD_READY = ("HOST-MOD-010", "The module did not become ready", "It did not answer within 10 seconds. Check the module logs.", Error, 504);
    HOST_MOD_DEPENDENTS = ("HOST-MOD-011", "Other modules depend on this one", "Disable the listed modules first, or confirm disabling them too.", Warn, 409);
    HOST_MOD_FS = ("HOST-MOD-012", "Could not change the module's files", "Check permissions under PF_DATA_DIR/modules.", Error, 500);
    HOST_MOD_NOT_INSTALLED = ("HOST-MOD-013", "Module is not installed", "Enable it under Settings, Modules.", Warn, 404);
    HOST_MOD_INSTALLED_MANIFEST = ("HOST-MOD-014", "An installed module is damaged", "Its module.json is missing or invalid. Disable and enable it again.", Error, 500);
    HOST_MOD_EXITED = ("HOST-MOD-015", "The module exited while starting", "Check the module logs shown with this error.", Error, 500);
    HOST_PROXY_UNAVAILABLE = ("HOST-PROXY-001", "Module unavailable", "The module is not running. See its state under Settings, Modules.", Warn, 503);
    HOST_PROXY_TIMEOUT = ("HOST-PROXY-002", "The module did not answer in time", "It took longer than 30 seconds. Check the module logs.", Warn, 504);
    HOST_PROXY_BAD_PATH = ("HOST-PROXY-003", "Invalid module path", "The request path could not be forwarded.", Warn, 400);
    HOST_RT_SERVE = ("HOST-RT-001", "The HTTP server stopped with an error", "Check the host logs. Another process may hold the port.", Critical, 500);
}
