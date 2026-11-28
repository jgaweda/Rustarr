//! This module's error catalogue (ARCH 17.1). Format `<OWNER>-<AREA>-<NNN>`; one code per
//! failure site; numbers are never reused. Areas: UP upstream, NORM, COL collector, DB, RT
//! routes, JOB, CFG.
pf_sdk::define_errors! {
    {{CONST}}_DB_RECORD = ("{{CODE}}-DB-001", "Could not record a sample", "Check the module logs; the disk may be full.", Error, 500);
    {{CONST}}_DB_RECENT = ("{{CODE}}-DB-002", "Could not read recent samples", "Check the module logs; the database may be locked.", Error, 500);
    {{CONST}}_DB_COUNT = ("{{CODE}}-DB-003", "Could not count samples", "Check the module logs; the database may be locked.", Error, 500);
    {{CONST}}_DB_RESET = ("{{CODE}}-DB-004", "Could not clear samples", "Check the module logs; the disk may be full.", Error, 500);
}
