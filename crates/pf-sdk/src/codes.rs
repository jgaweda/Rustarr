//! Error codes raised inside the SDK. One code per failure site (ARCH 17.1).
//! Numbers are never reused; move a removed code to `RETIRED` instead.
pf_core::define_errors! {
    SDK_CFG_ENV = ("SDK-CFG-001", "Module started without its environment", "Modules are started by the host. Do not run a module binary by hand without the PF_* variables (see docs/MODULES-GUIDE.md).", Critical, 500);
    SDK_CFG_MANIFEST = ("SDK-CFG-002", "The module's module.json is invalid", "Rebuild the pack; module.json must parse and its id must match the installed id.", Critical, 500);
    SDK_CFG_SETTING_UNKNOWN = ("SDK-CFG-003", "Unknown setting", "The setting key is not declared by this module.", Warn, 404);
    SDK_CFG_SETTING_INVALID = ("SDK-CFG-004", "Invalid setting value", "Check the value against the setting's type and limits.", Warn, 400);
    SDK_DB_OPEN = ("SDK-DB-001", "Could not open the module database", "Check that the module data directory is writable and the disk is not full.", Critical, 500);
    SDK_DB_MIGRATE = ("SDK-DB-002", "A database migration failed", "The database was left at the last good version. Check the module logs and report the code.", Critical, 500);
    SDK_DB_NEWER = ("SDK-DB-003", "The database is from a newer module version", "Re-install the newer version of this module, or roll back its data from a snapshot.", Critical, 500);
    SDK_DB_SETTINGS_READ = ("SDK-DB-004", "Could not read a setting", "Check the module logs; the database may be locked or damaged.", Error, 500);
    SDK_DB_SETTINGS_WRITE = ("SDK-DB-005", "Could not save a setting", "Check the module logs; the disk may be full.", Error, 500);
    SDK_DB_SETTINGS_DECODE = ("SDK-DB-006", "A stored setting has the wrong type", "Reset the setting to its default under Settings.", Error, 500);
    SDK_RT_TOKIO = ("SDK-RT-001", "Could not start the async runtime", "The system may be out of memory or threads.", Critical, 500);
    SDK_RT_START = ("SDK-RT-002", "The module failed to start", "See the chained code for the cause.", Critical, 500);
    SDK_RT_SERVE = ("SDK-RT-003", "The module server stopped with an error", "Check the module logs; the host restarts the module.", Error, 500);
    SDK_RT_DATA_DIR = ("SDK-RT-004", "Could not create the module data directory", "Check that the data directory is writable.", Critical, 500);
    SDK_HOST_CALL = ("SDK-HOST-001", "A call to the host failed", "The host may be restarting. The module retries automatically.", Warn, 502);
    SDK_COL_TIMEOUT = ("SDK-COL-001", "A collector did not finish in time", "The upstream service is slow or unreachable. Check its connection.", Warn, 504);
    SDK_RT_PANIC = ("SDK-PANIC-000", "The module panicked", "This is a bug. The host restarts the module. Report the code with the logs.", Critical, 500);
}
