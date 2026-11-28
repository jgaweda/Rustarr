//! This module's error catalogue (ARCH 17.1). Format `<OWNER>-<AREA>-<NNN>`; one code per
//! failure site; numbers are never reused. Areas: DB, HOST host API, RT routes (request
//! validation).
pf_sdk::define_errors! {
    DASHBOARD_DB_READ = ("DASHBOARD-DB-001", "Could not read the dashboard layout", "Check the module logs; the database may be locked or damaged.", Error, 500);
    DASHBOARD_DB_WRITE = ("DASHBOARD-DB-002", "Could not save the dashboard layout", "Check the module logs; the disk may be full.", Error, 500);
    DASHBOARD_DB_DELETE = ("DASHBOARD-DB-003", "Could not reset the dashboard layout", "Check the module logs; the disk may be full.", Error, 500);
    DASHBOARD_DB_DECODE = ("DASHBOARD-DB-004", "A stored dashboard layout is damaged", "The default layout is shown instead. Save or reset the layout to replace it.", Warn, 500);
    DASHBOARD_DB_ENCODE = ("DASHBOARD-DB-005", "Could not encode the dashboard layout", "This is a bug. Report the code with the logs.", Error, 500);
    DASHBOARD_HOST_WIDGETS = ("DASHBOARD-HOST-001", "Could not list the available widgets", "The host may be restarting. Reload the page in a moment.", Warn, 502);
    DASHBOARD_RT_TOO_MANY = ("DASHBOARD-RT-001", "The layout has too many widgets", "A layout holds at most 64 widgets. Remove some and save again.", Warn, 400);
    DASHBOARD_RT_UNKNOWN_WIDGET = ("DASHBOARD-RT-002", "The layout names a widget that is not available", "The module that provides it may be disabled. Reload the page and save again.", Warn, 400);
    DASHBOARD_RT_BAD_SIZE = ("DASHBOARD-RT-003", "A widget does not support the chosen size", "Pick one of the sizes the widget offers.", Warn, 400);
    DASHBOARD_RT_DUPLICATE = ("DASHBOARD-RT-004", "The same widget appears twice with the same settings", "A widget may appear more than once only with different settings.", Warn, 400);
    DASHBOARD_RT_CONFIG_TOO_LARGE = ("DASHBOARD-RT-005", "A widget's settings are too large", "Widget settings are limited to 4 KiB of JSON.", Warn, 400);
    DASHBOARD_RT_BAD_BODY = ("DASHBOARD-RT-006", "The layout request is not valid JSON", "Send { \"items\": [ { \"widget_id\", \"size\", \"config\" } ] }.", Warn, 400);
}
