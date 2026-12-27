# libuv decommission call-site survey (read-only)

Task: REQ-PURE-012 · task 5.3 (libuv decommission per the 1.4 survey: `bao_uloop` takeover, then delete `bun_libuv_sys`)
Role: research (read-only) — no code edits, no cargo invocation performed.
Deliverable: `/home/putao/code/rust/bao/eval/libuv-decommission-survey.md` (this file).
Anchor: `openspec/changes/full-pure-rust-program/tasks.md` items 1.4 and 5.3; gate column `eval/full-rust-ification-plan.md`.

## 1. Scope, method, and evidence hygiene

### Whitelist honored (per task contract)
`src/libuv_sys` (the `bun_libuv_sys` crate), `src/cares_sys` (`bun_cares_sys`), `src/errno` (`bun_errno`), `src/spawn_sys` (`bun_spawn_sys`), `src/sys` (`bun_sys`), `src/uws_sys` (`bun_uws_sys`), `src/bao_uloop` (`bao_uloop`), plus `Cargo.lock` for the dependency graph. `vendor/` trees, `csrc/`, profraw artifacts, and all out-of-tree crates were scanned read-only only for cross-reference of callers; no cargo build/test/check was run, no file was written except this survey.

### Method
Symbol counts were taken by a Python script (`/tmp/libuv_survey_count.py`, run with `python3 -I`) that walks every file under each whitelisted crate directory, skips NUL-prefixed binary blobs/profraw, and counts token hits of a word-bounded regex covering `uv_*`, `UV_*`, `libuv*`, `bun_libuv_sys`, `LIBUS_USE_LIBUV` per file with `file:line` and truncated text. Per-file hit lists were dumped to `/tmp/libuv_survey_hits.json` (machine-readable). Call-site detail was emitted with `/tmp/libuv_survey_files_line.py` and `/tmp/libuv_survey_calls.py` (Python; no shell grep of source). Reachability was computed from `Cargo.lock` tomllib (`/tmp/libuv_reach.py`): `bao_bin` reaches all five consumer crates plus `bao_uloop` and `bun_libuv_sys` (through `bun_errno`, which holds an unconditional dependency).

### State of the tree
Branch: `pure-rust-eval`. Working tree contains uncommitted edits (`CLAUDE.md`, `PRD/06-ACCEPTANCE.html`, `.spec/…`, `rust-toolchain.toml`, deletions of `scripts/daily-ops.sh` and systemd units, plus untracked `eval/` and `.claude/` artifacts). None of those touch the whitelisted trees' source except CLAUDE.md; the survey treats the tree as-is, read-only.

## 2. Dependency graph summary

`bun_libuv_sys` 0.2.2 (`src/libuv_sys`) is present in `Cargo.lock`. Its reverse dependencies in the lock (all reachable from `bao_bin` via the lock BFS, 1068 reachable crates):

| Crate | Version | `bun_libuv_sys` dependency gate | Reachable from `bao_bin`? | Live on Linux target? |
|---|---|---|---|---|
| `bun_errno` | 0.2.1 | unconditional `[dependencies]` line 22 (`errno/Cargo.toml`) | yes | yes (synthetic errno constants only) |
| `bun_cares_sys` | 0.2.1 | `target.'cfg(windows)'.dependencies` (`cares_sys/Cargo.toml:34`) | yes | no (cfg windows) |
| `bun_spawn_sys` | 0.2.2 | `target.'cfg(windows)'.dependencies` (`spawn_sys/Cargo.toml:31`) | yes | no (cfg windows) |
| `bun_sys` | 0.2.3 | `target.'cfg(windows)'.dependencies` (`sys/Cargo.toml:47`) | yes | no (cfg windows) |
| `bun_uws_sys` | 0.2.7 | `target.'cfg(windows)'.dependencies` (`uws_sys/Cargo.toml:48`) | yes | no (cfg windows) |

`bun_libuv_sys` build.rs (`src/libuv_sys/build.rs`): compiles the vendored oven-sh/libuv fork into static `uv` **only on `target_os == "windows"`**; non-windows returns early (declaration-only Rust crate, no C compile, no link flags). `links = "uv"` reserves the symbol set.

`bao_uloop` 0.2.4 (`src/bao_uloop`): depends on `bun_uws_sys`, `bun_sys`, `bun_dns`, `libc` (+ `bun_windows_sys` on windows) — **zero dependency on `bun_libuv_sys`**; zero `uv_*`/`libuv` symbol references anywhere (only comments, e.g. `src/bao_uloop/src/lib.rs:42-55,166-170,545`; `src/bao_uloop/src/addrinfo.rs:73` mentions `uv_getaddrinfo` only in prose).

## 3. Per-consumer-crate call-site inventory

For each consumer crate: every `uv_*`/`libuv*` reference with `file:line`, semantic role (loop run / timer / async / socket / dns / process / fs / misc), and whether `bao_uloop` already offers the equivalent (with `file:line` citation) or a new adapter is required.

### 3.1 `bun_cares_sys` (`src/cares_sys`) — DNS error-code table only, Windows-gated

| file:line | symbol | role | bao_uloop equivalent? |
|---|---|---|---|
| `src/cares_sys/Cargo.toml:34` | `bun_libuv_sys.workspace = true` | manifest dep | n/a (cfg windows) |
| `src/cares_sys/c_ares.rs:1942` | `use bun_libuv_sys as libuv;` | binding inside `Error::init_eai` | n/a |
| `src/cares_sys/c_ares.rs:1944` | `libuv::UV_EAI_NODATA` / `UV_EAI_NONAME` | errno constant | **No.** Pure data constants; no event-loop role. `bao_uloop` has no errno table. |
| `src/cares_sys/c_ares.rs:1950-1964` | `libuv::UV_EAI_AGAIN` … `UV_EAI_SOCKTYPE` | errno mapping match arms | **No.** |
| `src/cares_sys/c_ares.rs:2083` | comment `UV_EAI_NODATA/UV_EAI_NONAME` | prose | n/a |
| `src/cares_sys/lib.rs:15` | `pub(crate) use bun_libuv_sys::{sockaddr, sockaddr_in, sockaddr_in6};` (inside `#[cfg(windows)] pub mod winsock`) | type re-export | **No.** Type alias only; `bun_dns`/resolve uses `GetAddrInfoW`/`getaddrinfo` directly (worker thread + shared `bun_dns` cache), not libuv. |

**`bun_cares_sys` verdict:** libuv is used solely as a source of `UV_EAI_*` integer constants and `sockaddr*` typedefs, behind `#[cfg(windows)]`. No loop/timer/async/socket/process/fs role. `Error::init_eai` (`c_ares.rs:1939`) has **zero callers anywhere in `src`** (substring scan hit only the definition) — dead face candidate.

### 3.2 `bun_errno` (`src/errno`) — synthetic errno tables, unconditional dependency (the only one)

This is the cross-platform consumer: `errno/Cargo.toml:22` depends on `bun_libuv_sys` unconditionally (not cfg-gated), so `bun_libuv_sys` is built for every target (Rust-only on Linux/macOS; no C supply).

| file:line | symbol | role | bao_uloop equivalent? |
|---|---|---|---|
| `src/errno/lib.rs:32-84` | `__decl_uv_e!` macro / `__uv_e_rows!` | per-OS `uv_e` table (69 rows, IDENT/E/UV_E) | **No.** |
| `src/errno/lib.rs:93,100` | comment `-::bun_libuv_sys::$uv` | prose | n/a |
| `src/errno/lib.rs:110-178` | `__uv_e_rows!` rows `UV_E2BIG…UV_EUNATCH` | `(IDENT, E*, UV_E*)` triples | **No.** data rows |
| `src/errno/lib.rs:156-171` | `pub mod uv_e { __v! macro }` | `CHARSET` → `-::bun_libuv_sys::UV_ECHARSET`, `FTYPE` → `-::bun_libuv_sys::UV_EFTYPE` (lines 168,171); all other rows use `SystemErrno::$e as i32` | **No.** compile-time constants; no libuv runtime call |
| `src/errno/lib.rs:330-354` | `system_errno_name` | reverse lookup incl. Windows abs-normalise | **No.** (function over the table above) |
| `src/errno/lib.rs:421-437` | tests `UV_ENOENT`…`UV_EAI_NONAME` | assertions | n/a |
| `src/errno/linux_errno.rs:163-178` | `pub mod uv_e` + `__v!` arms | `CHARSET`/`FTYPE` → `-::bun_libuv_sys::$uv`; rest native | **No.** constants only |
| `src/errno/darwin_errno.rs:128-149` | `pub mod uv_e` | `CHARSET`/`NONET`/`REMOTEIO`/`UNATCH` → `-::bun_libuv_sys::$uv` | **No.** |
| `src/errno/freebsd_errno.rs:124-152` | `pub mod uv_e`; line 152 `pub use uv_e as UV_E;` | six synthetic rows → `-::bun_libuv_sys::$uv` | **No.** |
| `src/errno/windows_errno.rs:9-13` | `use bun_libuv_sys as uv;` | binding | n/a |
| `src/errno/windows_errno.rs:861-871` | `translate_uv_error_to_e` → `uv::uv_err_to_e_discriminant(code)` | pure Rust table lookup (`libuv.rs:2149`) | **No.** `uv_err_to_e_discriminant` is a `pub const fn` (no FFI) — could move into `bun_errno` |
| `src/errno/windows_errno.rs:876-883` | `uv_code_to_system_errno` → `uv::uv_err_to_e_discriminant(-c_int::from(mag))` | pure Rust | **No.** |
| `src/errno/windows_errno.rs:889-898` | `pub mod uv_e` — all 86 rows `-::bun_libuv_sys::$uv` | synthetic constants | **No.** |
| `src/errno/windows_errno.rs:874` | comment "canonical row table in bun_libuv_sys" | prose | n/a |

**`bun_errno` verdict:** libuv surface is pure data (negated errno literals + one const function `uv_err_to_e_discriminant`). Nothing here needs an event loop; `bao_uloop` offers nothing because none is needed. Decommission = copy the 7 synthetic constants (`UV_ECHARSET=-4080`, `UV_ENONET=-4056`, `UV_ENOTSUP=-4049`, `UV_EREMOTEIO=-4030`, `UV_EFTYPE=-4028`, `UV_ENODATA=-4024`, `UV_EUNATCH=-4023`, defined `src/libuv_sys/lib.rs:36-49`) into `bun_errno` and drop `bun_libuv_sys` from `errno/Cargo.toml:22`.

### 3.3 `bun_spawn_sys` (`src/spawn_sys`) — process pid/handle types, Windows-gated

| file:line | symbol | role | bao_uloop equivalent? |
|---|---|---|---|
| `src/spawn_sys/Cargo.toml:31` | `bun_libuv_sys.workspace = true` | manifest dep (cfg windows) | n/a |
| `src/spawn_sys/spawn_process.rs:32` | `pub type PidT = bun_libuv_sys::uv_pid_t;` (`#[cfg(windows)]`) | type alias (i32 on Windows) | **No.** |
| `src/spawn_sys/spawn_process.rs:52` | comment "`uv_rusage_t` … vendor FFI ABI in `bun_libuv_sys` and stays" | prose | n/a |
| `src/spawn_sys/spawn_process.rs:86` | `pub fn uv_getrusage(process: &mut bun_libuv_sys::uv_process_t) -> WinRusage` | **does not call any libuv function**; reads `process.process_handle` (a Win32 HANDLE) and calls Win32 `GetProcessTimes`/`GetProcessIoCounters`/`GetProcessMemoryInfo` | **No.** type/layout usage only; `uv_process_t` is a layout mirror consumed by `spawn/process.rs` (outside whitelist, `src/spawn/process.rs:278`) |
| `src/spawn_sys/lib.rs:185` | `pub use spawn_process::uv_getrusage;` (`#[cfg(windows)]` line 184) | re-export | n/a |
| `src/spawn_sys/posix_spawn.rs:137,491` | comments "libuv" | prose only | n/a |

**`bun_spawn_sys` verdict:** `uv_pid_t` type alias + `uv_process_t` layout mirror; no libuv symbol call at all in this crate. `uv_getrusage` is a Win32-based function. `bun_libuv_sys` needed only for type names.

### 3.4 `bun_sys` (`src/sys`) — Windows-only libuv-backed syscall face (`sys_uv`)

`sys/Cargo.toml:47`: `bun_libuv_sys` under `[target.'cfg(windows)'.dependencies]`; `src/sys/lib.rs:17` `#[cfg(windows)] pub extern crate bun_libuv_sys;`.

| file:line | symbol | role | bao_uloop equivalent? |
|---|---|---|---|
| `src/sys/lib.rs:1307-1309` | `pub type Stat = bun_libuv_sys::uv_stat_t;` (`#[cfg(windows)]`) | type alias | **No.** |
| `src/sys/lib.rs:1449-1453` | Tag consts `uv_spawn`, `uv_pipe`, `uv_tty_set_mode`, `uv_open_osfhandle`, `uv_os_homedir` | JS-facing syscall tag names only | n/a |
| `src/sys/lib.rs:1569-1573` | `"uv_spawn"`…`"uv_os_homedir"` strings | tag name table | n/a |
| `src/sys/lib.rs:3664-4543` `mod windows_impl` | `use super::windows::libuv as uv;` (line 3668) | libuv-backed ops on Windows | see below |
| `src/sys/lib.rs:4298-4304` | `uv::fs_t::uninitialized()` + `uv::uv_fs_futime(uv::Loop::get(), …)` (4300) + `req.deinit()` → `uv_fs_req_cleanup` (libuv.rs:1959) | **fs** (futimens) | **No.** new adapter (Win32) required |
| `src/sys/lib.rs:4313-4328` | `uv::uv_fs_utime(uv::Loop::get(), …)` (4315) | **fs** (utimens) | **No.** |
| `src/sys/lib.rs:4337-4349` | `uv::uv_fs_lutime(uv::Loop::get(), …)` (4339) | **fs** (lutimens) | **No.** |
| `src/sys/lib.rs:4407-4413` | `uv::uv_pipe(&mut fds, 0, 0)` (4409) | **socket/process** (pipe) | **No.** |
| `src/sys/lib.rs:4416-4424` | `uv::uv_guess_handle(fd.uv()) == uv::UV_TTY` (4422) | **misc** (isatty) | **No.** |
| `src/sys/lib.rs:4677,4697,4710,4718,4720,4726` | `PlatformIoVec = bun_libuv_sys::uv_buf_t`; `PlatformIoVecConst` layout assert vs `uv_buf_t`; `ULONG` | layout/type mirror | **No.** |
| `src/sys/lib.rs:4888-4894` | `StatFS = self::windows::libuv::uv_statfs_t` | type alias | **No.** |
| `src/sys/lib.rs:8107-8112` | `pub use bun_libuv_sys::{sockaddr, sockaddr_in, sockaddr_in6, sockaddr_storage};` (`#[cfg(windows)]`) | type re-export | **No.** |
| `src/sys/lib.rs:8359-8371` | `pub(super) use bun_libuv_sys::{sockaddr, sockaddr_in, sockaddr_in6, sockaddr_storage};` | type re-export | **No.** |
| `src/sys/lib.rs:8537` | comment reinterpret `bun_libuv_sys::sockaddr_in` | prose | n/a |
| `src/sys/lib.rs:8944` | `bun_libuv_sys::UV_FS_SYMLINK_JUNCTION` (in `symlink_or_junction` → `sys_uv::symlink_uv`) | constant | **No.** |
| `src/sys/sys_uv.rs` (entire file `#[cfg(windows)]`) | `use crate::windows::libuv as uv;` (line 12) | **fs** face (`uv_fs_open` 124, `uv_fs_mkdir` 152, `uv_fs_chmod` 180, `uv_fs_fchmod` 207, `uv_fs_statfs` 225, `uv_fs_chown` 253, `uv_fs_fchown` 283, `uv_fs_rmdir` 297, `uv_fs_unlink` 315, `uv_fs_readlink` 337, `uv_fs_rename` 389, `uv_fs_link` 410, `uv_fs_symlink` 434, `uv_fs_ftruncate` 465, `uv_fs_fstat` 480, `uv_fs_fdatasync` 496, `uv_fs_fsync` 511, `uv_fs_stat` 525, `uv_fs_lstat` 540, `uv_fs_read` 607, `uv_fs_write` 681) + `uv::Loop::get()` at 125,153,181,207,225,254,283,315,337,389,410,435,465,480,496,511,525,540,608,682 + `FsReq::drop` → `uv_fs_req_cleanup` | **fs** | **No.** new adapter (Win32 file APIs) required |
| `src/sys/fd.rs:24,159-176` | `uv::fs_t::uninitialized()` + `uv::uv_fs_close(uv::Loop::get(), …)` (166) + `from_libuv: true` | **fs** (close) Windows | **No.** |
| `src/sys/fd.rs:247` | `uv_open_osfhandle(self.native())?` | **fs** | **No.** |
| `src/sys/fd.rs:395-479` | `MovableIfWindowsFd` — comment references `uv_pipe`/`uv_tty` ownership | prose + type | **No.** |
| `src/sys/fd.rs:507-515` | `uv_open_osfhandle` wrapper calling `bun_core::fd::uv_open_osfhandle` | **fs** | **No.** |
| `src/sys/PosixStat.rs:4,33-34,135,202-203` | comments mirroring `uv_stat_t` | prose | n/a |
| `src/sys/windows/mod.rs:3283` | `pub use bun_libuv_sys as libuv;` | re-export (zero consumers `bun_sys::bun_libuv_sys` in tree — substring scan found none) | n/a |

**`bun_sys` verdict:** On Windows this is the dominant libuv face: all sync `uv_fs_*` calls (futimens/utimens/lutimens/pipe/fstat/etc.), `uv_pipe`, `uv_guess_handle`, `uv_fs_req_cleanup`, type aliases (`uv_stat_t`, `uv_buf_t`, `uv_statfs_t`, `uv_file`, `sockaddr*`), and `uv::Loop::get()` used as the loop argument to every synchronous fs call. On Linux/macOS every one of these faces is `#[cfg(windows)]`-compiled-out and `sys_uv` is an alias of the regular POSIX syscall surface (libc/rustix). `bao_uloop` offers no fs/socket replacement; a Win32-based adapter is required on Windows.

### 3.5 `bun_uws_sys` (`src/uws_sys`) — Windows eventing backend over libuv; loop, timer, async, socket

`uws_sys/Cargo.toml:48`: `bun_libuv_sys` under `[target.'cfg(windows)'.dependencies]`. build.rs compiles `csrc/bun-usockets/src/eventing/libuv.c` with `-DLIBUS_USE_LIBUV` on Windows (build.rs:92-93), resolves `<uv.h>` via `DEP_UV_INCLUDE` emitted by `bun_libuv_sys`'s `links = "uv"` (build.rs:114-137, 225, 418), and links libuv-derived libraries (build.rs:444-461).

| file:line | symbol | role | bao_uloop equivalent? |
|---|---|---|---|
| `src/uws_sys/build.rs:157-169` | `eventing/libuv.c` tripwire | C build gate | n/a (build) |
| `src/uws_sys/build.rs:224-225` | `c_build.include(&libuv_include)` for `#include <uv.h>` | C include face | n/a |
| `src/uws_sys/csrc/bun-usockets/src/eventing/libuv.c` (whole file, `#ifdef LIBUS_USE_LIBUV`) | `uv_run` 298 (`us_loop_pump`), 364 (`us_loop_free` flush), 400 (`us_loop_run`); `uv_loop_new` 310, `uv_loop_delete` 365; `uv_prepare_init/start/unref` 319-321; `uv_check_init/start/unref` 325-327; `uv_timer_init` 444 (`us_create_timer`); `uv_timer_start` 495 (`us_timer_set`); `uv_timer_stop` 467/493; `uv_close` 221/271/348/353/470; `uv_ref`/`uv_unref` 235/321/326/345/350/448/465; `uv_poll_init_socket` 213, `uv_poll_start` 74/116/239/257, `uv_poll_stop` 264, `uv_is_closing` 182; `poll_cb` 52-126 (UV_DISCONNECT/UV_PRIORITIZED/UV_READABLE/UV_WRITABLE/UV_EOF handling); `us_internal_async_wakeup` 547 → `uv_async_send`; `us_internal_async_set` 537 → `uv_async_init`; `us_socket_get_error` 550 (getsockopt SO_ERROR); `us_internal_libuv_peer_reset_probe` 29 (zero-byte send probe) | **loop run / timer / async / socket** | **No.** This IS the Windows uSockets eventing backend; `bao_uloop` does not own a Windows event loop (see §6). A Windows eventing replacement is required. |
| `src/uws_sys/csrc/bun-usockets/src/internal/eventing/libuv.h:30-50` | `struct us_loop_t { uv_loop_t *uv_loop; uv_prepare_t *uv_pre; uv_check_t *uv_check; struct us_timer_t *idle_sweep_timer; }`; `struct us_poll_t { uv_poll_t *uv_p; … }` | C struct mirrors | n/a (internal.h:62-63 includes it) |
| `src/uws_sys/csrc/bun-usockets/src/loop.c:51-71,128-130,145-147,167-170,435-439` | `us_internal_enable/disable_sweep_timer` → `us_create_timer`/`us_timer_set`; `us_internal_loop_data_init` sweep_timer; `us_internal_loop_data_free` → `us_timer_close`; `sweep_timer_cb`; `us_wakeup_loop` → `us_internal_async_wakeup` | **loop / timer / async** | **No.** |
| `src/uws_sys/csrc/bun-usockets/src/internal/loop_data.h:40-46,67-72` | `sweep_timer` (libuv) vs `sweep_next_tick_ns` (POSIX); `quic_timer` (libuv) | struct field | n/a |
| `src/uws_sys/csrc/bun-usockets/src/socket.c:230-234,246-250` | `group->loop->uv_loop->active_handles--` | **loop** bookkeeping | n/a |
| `src/uws_sys/csrc/bun-usockets/src/socket.c:782-784,827-829` | `uv_ref`/`uv_unref` on `s->p.uv_p` | **socket** keep-alive | n/a |
| `src/uws_sys/csrc/bun-usockets/src/bsd.c:73-80` | `uv__winsock_ensure` (Winsock init, libuv-provided on Windows) | **socket** | n/a |
| `src/uws_sys/csrc/bun-usockets/src/quic.c:146-150,171-178,506-511,530-532` | `us_quic_on_timer` → `us_quic_loop_process`; `uv_timer` armed for QUIC deadlines; num_polls vs uv_ref | **timer / socket** | n/a |
| `src/uws_sys/csrc/bun-usockets/src/context.c:645-649,738-742` | `loop->uv_loop->active_handles++/--` | **loop** bookkeeping | n/a |
| `src/uws_sys/csrc/bun-usockets/src/libusockets.h:771-778` | `#if defined(_WIN32) #define LIBUS_USE_LIBUV` default eventing | compile-time gate | n/a |
| `src/uws_sys/Loop.rs:7` | `#[cfg(windows)] use bun_libuv_sys as uv;` | binding | n/a |
| `src/uws_sys/Loop.rs:288-296` | `WindowsLoop { uv_loop: *mut uv::Loop, is_default, pre, check }` | struct wrapping libuv loop | n/a |
| `src/uws_sys/Loop.rs:309-313` | `WindowsLoop::get()` → `uws_get_loop_with_native(uv::Loop::get() as *mut c_void)` | **loop** accessor (seed uWS thread-local with libuv loop) | **No.** `bao_uloop::uws_get_loop` (lib.rs:96) declares the same extern from C `libuwsockets.a`; on Windows `uws_get_loop_with_native` consumes `uv::Loop::get()` |
| `src/uws_sys/Loop.rs:326-331` | `uv()` / `uv_mut()` → `&uv::Loop` / `&mut uv::Loop` | **loop** projection | **No.** |
| `src/uws_sys/Loop.rs:346-352` | `add_active`/`sub_active` → `uv_mut().add_active/sub_active` | **loop** bookkeeping | n/a |
| `src/uws_sys/Loop.rs:354-356` | `is_active()` → `uv::uv_loop_alive` | **loop** | **No.** |
| `src/uws_sys/Loop.rs:368-393` | `tick_with_timeout` → `us_loop_pump` (C → `uv_run(UV_RUN_NOWAIT)`, libuv.c:298) + sleep | **loop run** | **No.** |
| `src/uws_sys/Loop.rs:395-398` | `tick_without_idle` → `us_loop_pump` | **loop run** | **No.** |
| `src/uws_sys/Loop.rs:418-421` | `run()` → `us_loop_run` (C → `uv_run(UV_RUN_ONCE)`, libuv.c:400) | **loop run** | **No.** |
| `src/uws_sys/App.rs:537-552` | `seed_native_uws_loop()` → `uws_get_loop_with_native(bun_libuv_sys::Loop::get().cast())`, called at App::create (line 108-109) | **loop** seeding (invariant restore) | **No.** |
| `src/uws_sys/InternalLoopData.rs:27-30,44` | `sweep_timer: *mut Timer` / `quic_timer: *mut Timer` (`#[cfg(windows)]`) | struct fields | n/a |
| `src/uws_sys/SocketContext.rs:41,46,85` | comments only | prose | n/a |
| `src/uws_sys/socket.rs:371` | comment only | prose | n/a |
| `src/uws_sys/Timer.rs` | opaque `Timer` + externs `us_create_timer`/`us_timer_set`/`us_timer_close`; used by SpawnSyncEventLoop (`src/event_loop/SpawnSyncEventLoop.rs:382,389`) and BundleThread (`src/bundler/BundleThread.rs:235,242`) | **timer** | **No.** libuv timers on Windows; new adapter required |

**`bun_uws_sys` verdict:** libuv is the Windows event-loop substrate (loop run/pump, timers, async wakeup, socket polling via uv_poll_t). `bao_uloop` does **not** own a Rust event loop — its `bao_loop_tick` delegates to C `us_loop_run_bun_tick`/`us_loop_pump` (lib.rs:158-186), whose Windows arm calls `us_loop_pump` → `uv_run(NOWAIT)`. New Windows eventing adapter required; the POSIX arms (epoll/kqueue C backend) already bypass libuv entirely.

### 3.6 `bun_libuv_sys` internal usage chain (`src/libuv_sys`)

`libuv.rs` is `#[cfg(windows)]` (line 11); `lib.rs` (`#[cfg(not(windows))]`) exposes only `uv_dirent_type_t` + `UV_DIRENT_*` constants (lines 18-26) and synthetic errno literals `UV_ECHARSET=-4080`…`UV_EUNATCH=-4023` (lines 36-49) plus `UV_EXTERN`/style marks. `libuv.rs` is 3600 lines: 57 struct mirrors, 181 `UV_*` consts, 196 extern fn declarations, 54 wrapper call sites inside the crate itself.

**Internal `uv_run` / `uv_timer_init` / `uv_async_send` usage chain inside `libuv.rs`:**

| symbol | declaration | internal call sites (file:line) | called by within crate |
|---|---|---|---|
| `uv_run` | `libuv.rs:2774` (`pub fn uv_run(loop_, mode) -> c_int`) | `Loop::shutdown` EBUSY flush path `libuv.rs:451`; `Loop::tick` `libuv.rs:518`; `Loop::run` `libuv.rs:523`; `Loop::tick_with_timeout` `libuv.rs:528` (NoWait) | — |
| `uv_timer_init` | `libuv.rs:3039` | `Timer::init` `libuv.rs:1433` (panics on failure) | — |
| `uv_timer_start` | `libuv.rs:3040` | `Timer::start` `libuv.rs:1440` | — |
| `uv_timer_stop` | — | `Timer::stop` `libuv.rs:1447` | — |
| `uv_async_init` | `libuv.rs:3034` | `uv_async_t::init` `libuv.rs:1540` | — |
| `uv_async_send` | `libuv.rs:3036` | `uv_async_t::send` `libuv.rs:1547` (used by `Loop::wakeup` `libuv.rs:532`) | — |
| `uv_loop_init` | `libuv.rs:2766` | `Loop::get` `libuv.rs:427` (lazy TLS init) | — |
| `uv_loop_close` | `libuv.rs:2767` | `Loop::shutdown` `libuv.rs:444,454` | — |
| `uv_loop_alive` | — | `Loop::is_active` `libuv.rs:513` | — |
| `uv_stop` | — | `Loop::stop` `libuv.rs:508` | — |
| `uv_walk`/`uv_close` | — | `close_walk_cb` `libuv.rs:541-545`; `HandleMixin::close` `libuv.rs:621` | — |

`Loop` (`uv_loop_t`, `libuv.rs:359`) is a per-thread TLS singleton: `THREADLOCAL_LOOP_DATA`/`THREADLOCAL_LOOP` (lines 402-406), lazily `uv_loop_init`ed in `Loop::get()` (414-433), closed in `Loop::shutdown()` (437-460). `Loop::wakeup()` (531-533) sends on `wq_async: uv_async_t` (declared at 383), i.e. `uv_async_send`.

**What `uv_run` drives in bao's runtime (event loops live per mode):**

- **CLI mode (`bao run` / `bao eval` / `bao test`)**: `NodeRuntime` (bao_runtime) drives `timers::drain_and_check` → `MiniEventLoop::tick_once`/`tick_without_idle` → `uws_sys::Loop::tick_without_idle` (Loop.rs:217-222) → C `us_loop_pump` (Loop.rs:210-215, declared in lib.rs:172-178) → on Windows `uv_run(UV_RUN_NOWAIT)` (eventing/libuv.c:297-299). The JS thread's uWS loop is obtained via `bao_uloop::uws_get_loop()` (e.g. `src/bao_runtime/src/node_net.rs:1141-1156`, guarded by `WindowsLoop::get()` seed at 1153). HTTP servers run on `bun_http`'s `HTTPThread` (`src/http/HTTPThread.rs:1806-1826`): `uws_loop.tick()` → `WindowsLoop::run()` → `us_loop_run` → `uv_run(UV_RUN_ONCE)` on Windows. Timer deadline waits use `tick_with_timeout` (`src/bao_runtime/src/timers.rs:456-462`) → `WindowsLoop::tick_with_timeout` → `us_loop_pump` + bounded sleep.
- **Browser mode (`bao browser`)**: `BrowserRuntime::run_until`/`run_with_bridge` (`src/bao_browser/src/lib.rs:1122-1392`) pumps `servo.spin_event_loop()`; each servo ScriptThread installs `register_bao_event_loop_pump` (bao_browser/src/lib.rs:580) → `bun_runtime::timers::pump_embedder_thread` → same `tick_without_idle` path above; page-realm fetch ConcurrentTasks resolve through the per-ScriptThread MiniEventLoop/uWS loop. `PagePool::paint_pages_needing_repaint` drives compositing, not libuv.
- **CDP mode**: `cdp-server` (`src/cdp-server/src/server.rs`) uses `std::net::TcpListener` + `thread::spawn` + tungstenite — **no uWS/libuv loop at all**. `bao_cdp` uses `bun_uws::ws_client::WebSocketClient` for its ExternalBackend (CDP-over-WS), which rides whatever uws loop the caller threads use.
- **POSIX note:** on Linux/macOS the uWS eventing backend is C `epoll_kqueue.c` compiled by `bun_uws_sys` (`LIBUS_USE_EPOLL`/`KQUEUE`), and `uv_run` is **never linked or executed**. `bun_libuv_sys` on POSIX is a declaration-only crate: build.rs returns early (build.rs:100-107), libuv.rs is `#[cfg(windows)]`. Only the 7 synthetic errno literals and `UV_DIRENT_*` consts in `lib.rs` are visible, consumed by `bun_errno`.

## 4. `bao_uloop` coverage map (what it does/doesn't offer vs libuv)

`bao_uloop` is a thin Rust-side glue/ABI shim over C uSockets, **not** an owning Rust event loop. Per its own docs (`src/bao_uloop/src/lib.rs:1-55`): since the BUG-353/A' cleanup the loop entry points are `extern "C"` imports resolved from `libusockets.a`/`libuwsockets.a`; every loop in the process is C-owned; `bao_loop_tick` is pure delegation.

| libuv role | bao_uloop status | file:line | verdict |
|---|---|---|---|
| loop run/tick (`uv_run`) | `bao_loop_tick` delegates to C `us_loop_run_bun_tick` (POSIX) or C `us_loop_pump` (Windows → `uv_run(NOWAIT)`) | lib.rs:158-186 | **Not a replacement.** It *drives* the libuv backend on Windows instead of bypassing it. |
| timer (`uv_timer_init/start`) | nothing | — | **new adapter required** |
| async wakeup (`uv_async_init/uv_async_send`) | nothing in Rust; C `us_internal_async_wakeup` exists | poll.rs:171-172 (`us_wakeup_loop` extern) | **new adapter required** (Windows) |
| socket poll (`uv_poll_*`) | nothing in Rust; C `us_poll_*` ABI declared | poll.rs:313-369 (externs), `dispatch_ready_polls` oracle twin at 409 has **no production caller** | **new adapter required** (Windows) |
| fs (`uv_fs_*`) | nothing | — | **new adapter required** (Windows sys_uv face) |
| process spawn (`uv_spawn`) | nothing | — | **new adapter required** (Windows spawn face) |
| dns (`uv_getaddrinfo`) | `Bun__addrinfo_*` seam uses shared `bun_dns` cache + `getaddrinfo`/`GetAddrInfoW` worker — **not** libuv | addrinfo.rs (whole file) | already replaced |
| error translation (`uv_err_to_e_discriminant`) | pure `pub const fn` in `libuv.rs:2149`; `bun_errno` consumes | errno/windows_errno.rs:863,877 | move into `bun_errno` |
| errno constants (`UV_ECHARSET`… etc.) | `lib.rs:36-49` | errno per-OS `uv_e` modules | move into `bun_errno` |

So: `bao_uloop` takeover applies cleanly only to the DNS seam (already done) and the loop ABI externs (already declared); it does **not** currently offer timer/async/socket/fs/process equivalents on Windows. The decommission plan must treat `uv_run`/timer/async/socket as requiring a Windows eventing adapter (or dropping Windows support for the uWS libuv backend) before `bun_libuv_sys` can be deleted.

## 5. Faces dead in bao's live graph

Criteria: symbol present/compiled in the graph but never called from `bao_bin` (textual scan over `src`, excluding vendor/csrc; cfg-gated faces are compiled-out on Linux and listed separately).

**Compiled-out on Linux (cfg windows) — whole faces dead on the live Linux target:**
- All of `src/sys/sys_uv.rs` (`#[cfg(windows)]`) — the entire `uv_fs_*`/`uv_pipe`/`uv_guess_handle` face.
- `src/sys/windows_impl` libuv-backed ops in `src/sys/lib.rs:3664-4543` (`#[cfg(windows)]`).
- `src/sys/windows/mod.rs:3283` `pub use bun_libuv_sys as libuv;` — zero consumers (`bun_sys::bun_libuv_sys` occurs nowhere in `src`).
- `src/uws_sys` `WindowsLoop` methods and C `eventing/libuv.c` (`LIBUS_USE_LIBUV` arm) — compiled only for Windows targets.
- `src/cares_sys` `winsock` module (`lib.rs:9-30`, cfg windows) and `c_ares.rs:1940-1966` windows arm of `init_eai`.

**Dead even within Windows-gated code (no call site found in `src`):**
- `cares_sys::c_ares::Error::init_eai` (`c_ares.rs:1939`) — **zero callers** in the whole tree (only its own definition matched `init_eai`). Its `UV_EAI_*` match table is unreachable if the function is never called.
- `bun_libuv_sys::Loop::shutdown` (`libuv.rs:437-460`) — definition only, no caller.
- `bun_libuv_sys::Loop::dump_active_handles` (`libuv.rs:535-538`) — definition only.
- `bun_libuv_sys::uv_os_homedir` (`libuv.rs:3088`) — declaration only, no caller (Tag name `uv_os_homedir` exists at `sys/lib.rs:1453,1573` but no call).
- `bun_libuv_sys::UV_DIRENT_*` constants (`lib.rs:19-26`, `libuv.rs:2621-2628`) — zero external consumers; `node_internal_fs_modules.rs:209-211` redefines them locally.
- `bun_libuv_sys::Loop::wakeup`/`wq_async` (`libuv.rs:531-533`, field at 383) — no Rust caller; wakeups go through `UwsLoop::wakeup` → C `us_wakeup_loop`.
- `uv_read_start`/`uv_try_write`/`uv_write` wrapper call sites inside `libuv.rs` itself are used by `StreamReader`/`WriteStream` impls (e.g. `libuv.rs:703`, `790`, `947`, `995`) — internal to the crate, reachable only if those types are instantiated on Windows.

## 6. Decommission plan (read-only survey output; no code edits, no cargo in this task)

Precondition: this survey is the inventory; no code changes are part of it.

### Step 1 — errno: cut the unconditional `bun_libuv_sys` dependency
- Move the 7 synthetic errno literals (`UV_ECHARSET`=-4080, `UV_ENONET`=-4056, `UV_ENOTSUP`=-4049, `UV_EREMOTEIO`=-4030, `UV_EFTYPE`=-4028, `UV_ENODATA`=-4024, `UV_EUNATCH`=-4023, currently `src/libuv_sys/lib.rs:36-49`) and `uv_err_to_e_discriminant` (pure const fn, `src/libuv_sys/lib.rs:2149`) into `bun_errno`; update per-OS `uv_e` modules (`linux_errno.rs:168/171`, `darwin_errno.rs:133/136/139/142`, `freebsd_errno.rs:129/132/135/138/141/144`, `windows_errno.rs:894`) to reference the new home; remove `bun_libuv_sys.workspace = true` from `errno/Cargo.toml:22`.
- Gate: `cargo check -p bun_errno` (all targets) passes; Cargo.lock assertion: `bun_libuv_sys` remaining direct consumers = `{bun_cares_sys, bun_spawn_sys, bun_sys, bun_uws_sys}`, all cfg(windows)-gated.

### Step 2 — Verify POSIX cleanliness
- Confirm `bun_libuv_sys` builds declaration-only on Linux/macOS (build.rs early return at build.rs:100-107; `lib.rs` `#[cfg(not(windows))]` surface only constants; `libuv.rs` `#[cfg(windows)]`).
- Gate: farm `cargo check -p bao_bin` green; lock assertion no POSIX path compiles `vendor/libuv` C sources (323 C files / 38 headers in `vendor/libuv` are unused off Windows; build.rs compiles only 12 shared + 25 Windows sources).

### Step 3 — Windows eventing backend replacement (hard dependency)
- Replace `src/uws_sys/csrc/bun-usockets/src/eventing/libuv.c` (`LIBUS_USE_LIBUV`): `uv_run` (298/364/400), `uv_loop_new`/`uv_loop_delete` (310/365), prepare/check handles (319-327), sweep+QUIC timers (`us_create_timer`/`us_timer_set` 444/495), wakeup async (`uv_async_init`/`uv_async_send` 537/547), socket `uv_poll_*` (213/239/264), `us_wakeup_loop` → `uv_async_send` (174-179). No equivalent exists in `bao_uloop` today; a Windows IOCP/WaitForMultipleObjects eventing backend (or explicit Windows support sunset) is required before libuv can leave.
- Dependent Windows faces: `src/uws_sys/Loop.rs` (`WindowsLoop`, uv_loop projection at 326-331), `App.rs` `seed_native_uws_loop` (537-552), `src/sys/sys_uv.rs` (~20 `uv_fs_*` calls + `uv_pipe` + `uv_guess_handle`), `src/sys/lib.rs` windows_impl (`uv_fs_futime`/`utime`/`lutime`/`pipe`/`isatty`), `src/event_loop/SpawnSyncEventLoop.rs` libuv timer (372-389), `src/io/*` (`PipeReader`/`PipeWriter`/`source.rs`/`windows_event_loop.rs` uv pipe/tty/fs + `us_loop_run`/`us_wakeup_loop`), `src/spawn/process.rs` `uv_spawn`/`uv_process_t`/pipes, `src/install/*` uv pipes, `src/bundler/BundleThread.rs` uv timer.
- Gate per Windows-facing sub-step: cross-compile `cargo check --target x86_64-pc-windows-msvc -p bao_bin` green; `bun_libuv_sys` C supply no longer linked.

### Step 4 — Delete `bun_libuv_sys`
- Remove crate (`src/libuv_sys`), its `vendor/libuv` tree (323 C sources, only 37 compiled on Windows), `deps/libuv` header face under `uws_sys/csrc/bun-usockets/src/deps/libuv` (vendored but not on any build.rs include path — vestigial), `links = "uv"`, and the `bun_libuv_sys` entry from `Cargo.lock`.
- Gate: `cargo check -p bao_bin` green (Linux); lock assertion `bun_libuv_sys` absent; Windows gate after Step 3 completes.

### Sequence note
Steps 1-2 can proceed without Windows work (they only remove POSIX-visible constants). Steps 3-4 are blocked on a Windows eventing adapter; until then `bun_libuv_sys` stays as the Windows libuv supply (issue #34 context). Per the task contract's stop condition: any crate directory absent or symbol unlocatable after reading the whitelisted trees is recorded as an open question — none occurred; all whitelisted trees were read.

## 7. Open questions (read-only survey)

1. `bun_cares_sys::Error::init_eai` is textually uncalled anywhere in `src` — confirm whether registry/other out-of-whitelist consumers call it before declaring dead.
2. Whether any non-whitelisted consumer (e.g. `bun_install`, `bun_runtime` node_* faces) relies on `bun_sys::windows::libuv` re-export beyond the files listed in §3.5/§3.6 — these are out of scope for this read-only survey but block Step 3 completeness on Windows.
3. Windows is a Supported tier per `docs/platform-support.md`; libuv removal on Windows requires an eventing adapter before cutover — no decision on adapter shape is made here.

## 8. Artifacts (not committed)

- `/tmp/libuv_survey_count.py` — token counter (Python, `-I`).
- `/tmp/libuv_survey_hits.json` — per-crate token counts + `file:line` hit lists (machine-readable).
- `/tmp/libuv_survey_files_line.py`, `/tmp/libuv_survey_calls.py`, `/tmp/libuv_reach.py`, `/tmp/libuv_lock_scan.py`, `/tmp/libuv_transitive.py`, `/tmp/libuv_methods_scan.py`, `/tmp/libuv_final_checks.py` — read-only survey scripts.
- No file under `/home/putao/code/rust/bao` was modified or created except this survey; no cargo invocation was performed.
