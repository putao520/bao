// @trace TEST-ENG-8-SQLITE [req:REQ-ENG-008] [level:integration]
// P0 vector-level regression tests for the bun:sqlite parameter-binding
// silent-fake (v-surface audit): statement run/get/all and database query/run
// called stmt.execute([])/stmt.query([]) — JS arguments were never forwarded,
// so every parameterized query failed with "got 0, needed N".
//
// Coverage: all three bun:sqlite binding forms (variadic / array / named with
// implicit sigil), NULL/blob/bool/float values, prepared-statement reuse, the
// one-shot db.query/db.run forms, explicit binding errors, and an independent
// cross-check of the persisted rows by reopening the file through the turso
// sync driver (G2: turso self-read replaces the direct rusqlite oracle).

use bao_engine::context::JsContext;
#[path = "common/mod.rs"]
mod common;

use common::eval_string_dbg as eval_string;

#[test]
fn test_bun_sqlite_parameter_binding_forms() {
    bun_runtime::install_exit_handler();
    bun_runtime::bun_api::init_process_start();
    let mut ctx = JsContext::for_test().expect("Failed to create JSContext");
    ctx.set_global_setup(bun_runtime::globals::install_all);

    let db_path = std::env::temp_dir().join("bao_p0_sqlite_params_test.db");
    let db_path_str = db_path.to_str().unwrap().to_string();
    let _ = std::fs::remove_file(&db_path);

    let results = eval_string(
        &mut ctx,
        &format!(
            r#"
        var {{ Database }} = require('bun:sqlite');
        var out = [];
        function check(name, fn) {{
            try {{ out.push(name + ':' + (fn() ? 'PASS' : 'FAIL')); }}
            catch (e) {{ out.push(name + ':ERROR:' + (e.message || e)); }}
        }}

        var db = new Database({db_path:?});
        db.exec('CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT, score REAL, flags INTEGER, data BLOB)');

        // ── Positional: variadic form ──
        var ins = db.prepare('INSERT INTO t (name, score, flags, data) VALUES (?, ?, ?, ?)');
        check('variadic_run', function () {{
            var r = ins.run('alice', 91.5, 1, Buffer.from([1,2,3]));
            return r.changes === 1 && typeof r.lastInsertRowid === 'number';
        }});
        // ── Positional: array form ──
        check('array_run', function () {{
            var r = ins.run(['bob', 80.25, 0, null]);
            return r.changes === 1;
        }});

        // ── Named: implicit sigil inference (the object key without its
        // sigil binds the $-prefixed SQL parameter) ──
        check('named_implicit_get', function () {{
            var row = db.prepare('SELECT name, score FROM t WHERE name = $name').get({{ name: 'alice' }});
            return row && row.name === 'alice' && row.score === 91.5;
        }});
        // ── Named: explicit sigils $x / :x / @x ──
        check('named_explicit_get', function () {{
            var a = db.prepare('SELECT id FROM t WHERE name = $tgt').get({{ $tgt: 'alice' }});
            var b = db.prepare('SELECT id FROM t WHERE name = :tgt').get({{ ':tgt': 'bob' }});
            var c = db.prepare('SELECT id FROM t WHERE name = @tgt').get({{ '@tgt': 'alice' }});
            return a && b && c && a.id === c.id;
        }});
        // ── Named: run with bound values ──
        check('named_run', function () {{
            var r = db.prepare('UPDATE t SET score = score + :bonus WHERE name = :who')
                .run({{ ':bonus': 0.5, ':who': 'bob' }});
            return r.changes === 1;
        }});

        // ── Value fidelity ──
        check('null_value', function () {{
            var row = db.prepare('SELECT data FROM t WHERE name = ?').get('bob');
            return row && row.data === null;
        }});
        check('blob_roundtrip', function () {{
            var row = db.prepare('SELECT data FROM t WHERE name = ?').get('alice');
            if (!row || !row.data) return false;
            var b = row.data;
            return (Buffer.isBuffer(b) || b instanceof Uint8Array)
                && b.length === 3 && b[0] === 1 && b[1] === 2 && b[2] === 3;
        }});
        check('bool_binds_as_int', function () {{
            db.prepare('INSERT INTO t (name, flags) VALUES (?, ?)').run('boolrow', true);
            var row = db.prepare('SELECT flags, typeof(flags) AS ty FROM t WHERE name = ?').get('boolrow');
            return row && row.flags === 1 && row.ty === 'integer';
        }});
        check('float_stays_real', function () {{
            var row = db.prepare('SELECT score, typeof(score) AS ty FROM t WHERE name = ?').get('bob');
            return row && row.score === 80.75 && row.ty === 'real';
        }});

        // ── Prepared statement reuse: rebind different values each call ──
        check('prepared_reuse', function () {{
            var byName = db.prepare('SELECT id FROM t WHERE name = ?');
            var a = byName.get('alice');
            var b = byName.get('bob');
            var a2 = byName.get('alice');
            return a && b && a.id !== b.id && a.id === a2.id;
        }});

        // ── get() with no params / all() ──
        check('get_no_params', function () {{
            var row = db.prepare('SELECT COUNT(*) AS c FROM t').get();
            return row && row.c === 3;
        }});
        check('all_positional', function () {{
            var rows = db.prepare('SELECT name FROM t WHERE score > ? ORDER BY id').all(50);
            return rows.length === 2 && rows[0].name === 'alice' && rows[1].name === 'bob';
        }});

        // ── One-shot db.query / db.run with parameters ──
        // (db.query is a Statement alias — upstream bun:sqlite semantics;
        // params bind at .get/.all time, no eager row materialization)
        check('db_query_params', function () {{
            var row = db.query('SELECT name FROM t WHERE name = ?').get('alice');
            return row.name === 'alice';
        }});
        check('db_run_params', function () {{
            var r = db.run('UPDATE t SET flags = ? WHERE name = ?', 7, 'alice');
            return r.changes === 1;
        }});
        check('db_run_change_visible', function () {{
            var row = db.query('SELECT flags FROM t WHERE name = ?').get('alice');
            return row.flags === 7;
        }});

        // ── Error surfaces (explicit, not silent) ──
        check('too_few_params_throws', function () {{
            try {{ db.prepare('SELECT ? + ?').get(1); return false; }}
            catch (e) {{ return /parameter/i.test(e.message || ''); }}
        }});
        check('missing_named_param_throws', function () {{
            try {{ db.prepare('SELECT $a').get({{ }}); return false; }}
            catch (e) {{ return true; }}
        }});
        check('bad_sql_throws', function () {{
            try {{ db.prepare('SELECT * FROM nosuchtable').all(); return false; }}
            catch (e) {{ return /nosuchtable/i.test(e.message || ''); }}
        }});

        try {{ db.close(); }} catch (e) {{}}
        out.join('|')
        "#,
            db_path = db_path_str,
        ),
    );

    let mut all_passed = true;
    // Fake-green guard: the eval helper maps a thrown script or a non-string
    // return to "", so an empty battery must fail loudly instead of letting
    // the split loop below pass vacuously.
    assert!(
        !results.is_empty(),
        "battery probe produced no results (uncaught throw or non-string return)"
    );
    for item in results.split('|') {
        if !item.contains(":PASS") {
            eprintln!("  FAIL: {}", item);
            all_passed = false;
        }
    }
    assert!(
        all_passed,
        "bun:sqlite parameter binding tests should pass. Results: {}",
        results
    );

    // ── Independent cross-check: reopen the persisted file through the turso
    // sync driver (G2: turso self-read replaces the direct rusqlite oracle)
    // and verify the JS-written rows persist byte-exact.
    {
        let db =
            turso_sdk_kit::rsapi::TursoDatabase::new(turso_sdk_kit::rsapi::TursoDatabaseConfig {
                path: db_path_str.clone(),
                experimental_features: None,
                async_io: false,
                encryption: None,
                vfs: turso_sdk_kit::IoBackend::Default,
                io: None,
                db_file: None,
                page_codec: None,
                open_flags: Default::default(),
            });
        let io_result = db.open().expect("open db for cross-check");
        assert!(!io_result.is_io(), "sync open must not return IO");
        let conn = db.connect().expect("connect db for cross-check");
        let mut stmt = conn
            .prepare_single("SELECT name, score, flags, data FROM t WHERE name = 'alice'")
            .expect("prepare alice row");
        match stmt.step(None).expect("step alice row") {
            turso_sdk_kit::rsapi::TursoStatusCode::Row => {
                let name = stmt
                    .row_value(0)
                    .expect("name")
                    .to_text()
                    .unwrap_or("")
                    .to_string();
                let score = match stmt.row_value(1).expect("score") {
                    turso_sdk_kit::rsapi::Value::Numeric(turso_sdk_kit::rsapi::Numeric::Float(
                        f,
                    )) => f64::from(f),
                    turso_sdk_kit::rsapi::Value::Numeric(
                        turso_sdk_kit::rsapi::Numeric::Integer(i),
                    ) => i as f64,
                    other => panic!("expected numeric score, got {other:?}"),
                };
                let flags = stmt.row_value(2).expect("flags").as_int().unwrap_or(-1);
                let blob = stmt
                    .row_value(3)
                    .expect("blob")
                    .to_blob()
                    .map(|b| b.to_vec());
                assert_eq!(name, "alice");
                assert_eq!(score, 91.5);
                assert_eq!(flags, 7);
                assert_eq!(blob.as_deref(), Some(&[1u8, 2, 3][..]));
            }
            other => panic!("expected alice row, got {other:?}"),
        }

        let mut count_stmt = conn
            .prepare_single("SELECT COUNT(*) FROM t")
            .expect("prepare count rows");
        match count_stmt.step(None).expect("step count rows") {
            turso_sdk_kit::rsapi::TursoStatusCode::Row => {
                let count = count_stmt
                    .row_value(0)
                    .expect("count")
                    .as_int()
                    .unwrap_or(-1);
                assert_eq!(count, 3, "alice + bob + boolrow");
            }
            other => panic!("expected count row, got {other:?}"),
        }
    }

    let _ = std::fs::remove_file(&db_path);
    bun_runtime::shutdown_thread_sm();
}

#[test]
fn test_bun_sqlite_in_memory_all_forms() {
    bun_runtime::install_exit_handler();
    bun_runtime::bun_api::init_process_start();
    let mut ctx = JsContext::for_test().expect("Failed to create JSContext");
    ctx.set_global_setup(bun_runtime::globals::install_all);

    let results = eval_string(
        &mut ctx,
        r#"
        var { Database } = require('bun:sqlite');
        var out = [];
        function check(name, fn) {
            try { out.push(name + ':' + (fn() ? 'PASS' : 'FAIL')); }
            catch (e) { out.push(name + ':ERROR:' + (e.message || e)); }
        }
        var db = new Database(':memory:');
        db.exec('CREATE TABLE kv (k TEXT PRIMARY KEY, v INTEGER)');
        var put = db.prepare('INSERT OR REPLACE INTO kv (k, v) VALUES (?, ?)');
        put.run('a', 1); put.run('b', 2); put.run('c', 3);
        check('variadic', function () {
            return db.prepare('SELECT v FROM kv WHERE k = ?').get('b').v === 2;
        });
        check('array', function () {
            return db.prepare('SELECT v FROM kv WHERE k = ?').get(['c']).v === 3;
        });
        check('named_implicit', function () {
            return db.prepare('SELECT v FROM kv WHERE k = $k').get({ k: 'a' }).v === 1;
        });
        check('integer_exact', function () {
            var row = db.prepare('SELECT typeof(v) AS ty FROM kv WHERE k = ?').get('a');
            return row.ty === 'integer';
        });
        check('big_int_binding', function () {
            // 2^32 — outside i32, exactly representable as a JS double.
            db.prepare('INSERT INTO kv (k, v) VALUES (?, ?)').run('big', 4294967296n);
            return db.prepare('SELECT v FROM kv WHERE k = ?').get('big').v === 4294967296;
        });
        try { db.close(); } catch (e) {}
        out.join('|')
        "#,
    );

    let mut all_passed = true;
    // Fake-green guard: the eval helper maps a thrown script or a non-string
    // return to "", so an empty battery must fail loudly instead of letting
    // the split loop below pass vacuously.
    assert!(
        !results.is_empty(),
        "battery probe produced no results (uncaught throw or non-string return)"
    );
    for item in results.split('|') {
        if !item.contains(":PASS") {
            eprintln!("  FAIL: {}", item);
            all_passed = false;
        }
    }
    assert!(
        all_passed,
        "in-memory sqlite param tests should pass. Results: {}",
        results
    );
    bun_runtime::shutdown_thread_sm();
}
