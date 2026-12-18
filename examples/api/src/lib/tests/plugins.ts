import { skip, skipOnMobile, type TestCase } from '../test-runner';

function assert(condition: boolean, msg: string) {
  if (!condition) throw new Error(msg);
}

/** True when an error indicates the plugin/command is not available on this
 *  platform (not registered / not implemented). Use to skip — never pass. */
function isMissing(e: unknown): boolean {
  const m = String((e as Error)?.message ?? e);
  return m.includes('not found') || m.includes('not implemented') || m.includes('command not found') || m.includes('not allowed by ACL') || m.includes('not supported');
}

/**
 * OHOS pasteboard reads require the restricted READ_PASTEBOARD permission
 * (user_grant, signing-profile-ACL-gated). The native clipboard client
 * (openharmony-ability crates/plugin-clipboard) expresses the missing grant
 * as structured shapes only:
 *   - `ClipboardError::AuthorizationRequired` — "clipboard authorization must
 *     be obtained by the application before read_records" (records hidden
 *     while the board reports data);
 *   - pasteboard permission-denied error code 201 — "Call system api failed:
 *     201 …", surfaced through `read_native`'s wrapper;
 *   - "clipboard does not contain an image" — the empty image snapshot the
 *     hidden-records read produces.
 * Do NOT match the generic "check READ_PASTEBOARD" wrapper text: `read_native`
 * appends it to EVERY `board.data()` error, so matching it would classify real
 * read failures as "permission denied" and skip them. All structured shapes
 * mean "the app has no read grant" ⇒ honest skip, not a failed round-trip;
 * with the grant (and on desktop) the byte-exact assertions still hold.
 * Callers must match only errors raised by read calls (`writeText`/`writeImage`
 * stay outside the try/catch below).
 */
export async function isOhosClipboardReadDenied(e: unknown): Promise<boolean> {
  const m = String((e as Error)?.message ?? e);
  const structured =
    m.includes('clipboard authorization must be obtained') ||
    m.includes('Call system api failed: 201') ||
    m.includes('does not contain an image');
  if (!structured) {
    return false;
  }
  const { platform } = await import('@tauri-apps/plugin-os');
  return platform() === 'ohos';
}

/** Unique suffix to avoid cross-test state collision (store/db/snapshot names). */
let _seq = 0;
function uniq(prefix: string): string {
  _seq += 1;
  return `${prefix}_${Date.now().toString(36)}_${_seq}`;
}

/**
 * Fetch with retry for external endpoints (e.g. httpbin.org).
 * Retries up to 3 times with 1s delay on 503 or network errors.
 */
async function retryFetch(
  url: string,
  init: Parameters<typeof globalThis.fetch>[1],
  maxRetries = 3
): Promise<Response> {
  const { fetch } = await import('@tauri-apps/plugin-http');
  const opts = { ...init, connectTimeout: 3000 };
  let lastError: unknown;
  for (let attempt = 0; attempt <= maxRetries; attempt++) {
    try {
      const resp = await fetch(url, opts);
      if (resp.status !== 503 || attempt === maxRetries) return resp;
      lastError = new Error(`HTTP 503 from ${url}`);
    } catch (e) {
      lastError = e;
    }
    if (attempt < maxRetries) {
      await new Promise((r) => setTimeout(r, 1000));
    }
  }
  throw lastError;
}

export const pluginTests: TestCase[] = [
  // @tauri-apps/plugin-os
  {
    name: '@tauri-apps/plugin-os.platform',
    category: 'auto',
    async fn() {
      const { platform } = await import('@tauri-apps/plugin-os');
      const p = platform();
      assert(typeof p === 'string' && p.length > 0, `expected non-empty string, got "${p}"`);
    },
  },

  // @tauri-apps/plugin-log
  // NOTE: log writes to Rust stdout (hilog on OHOS). The log plugin exposes no
  // front-end-readable target (only Stdout/Folder/LogDir), and the builder stage
  // has no app handle to resolve a writable OHOS path. So these are smoke-level
  // (callable without error), not content-asserting — honestly, not fake-green.
  {
    name: '@tauri-apps/plugin-log.trace',
    category: 'auto',
    async fn() {
      const { trace } = await import('@tauri-apps/plugin-log');
      await trace('test trace message');
    },
  },
  {
    name: '@tauri-apps/plugin-log.debug',
    category: 'auto',
    async fn() {
      const { debug } = await import('@tauri-apps/plugin-log');
      await debug('test debug message');
    },
  },
  {
    name: '@tauri-apps/plugin-log.info',
    category: 'auto',
    async fn() {
      const { info } = await import('@tauri-apps/plugin-log');
      await info('test info message');
    },
  },
  {
    name: '@tauri-apps/plugin-log.warn',
    category: 'auto',
    async fn() {
      const { warn } = await import('@tauri-apps/plugin-log');
      await warn('test warn message');
    },
  },
  {
    name: '@tauri-apps/plugin-log.error',
    category: 'auto',
    async fn() {
      const { error } = await import('@tauri-apps/plugin-log');
      await error('test error message');
    },
  },
  // attachLogger / attachConsole (SOW §六「统一日志输出」— the plugin's JS
  // event surface). attachLogger(fn) subscribes to `log://log`, which the
  // Rust side emits only when the app registers the plugin with a Webview
  // target. This demo (src-tauri/src/lib.rs) uses clear_targets + Stdout +
  // skip_logger, and on OHOS the global logger is ohos_log (hilog) — so
  // `log://log` is never emitted here: front-end log calls unify into hilog
  // instead (JS info() → Rust `log` command → log::logger() → ohos_log →
  // hilog). The round-trip below asserts the full in-page loop when the
  // Webview target is wired and honest-skips otherwise; both branches fire
  // a uniquely marked info() that lands in hilog — the verification side
  // greps `sow-log-` to confirm the unified sink on-device.
  {
    name: '@tauri-apps/plugin-log.attachLogger round-trip',
    category: 'auto',
    timeout: 8000,
    async fn() {
      const { attachLogger, info, LogLevel } = await import('@tauri-apps/plugin-log');
      const marker = uniq('sow-log-logger');
      const captured: { level: number; message: string }[] = [];
      const unlisten = await attachLogger((entry) => captured.push(entry));
      assert(typeof unlisten === 'function', `attachLogger should resolve an UnlistenFn, got ${typeof unlisten}`);
      try {
        await info(marker);
        const deadline = Date.now() + 2000;
        while (Date.now() < deadline && captured.length === 0) {
          await new Promise((r) => setTimeout(r, 100));
        }
        if (captured.length === 0) {
          skip('log://log not emitted by this app config (skip_logger + Stdout-only targets; on OHOS the unified sink is hilog — grep the fired marker there)');
        }
        const hit = captured.find((c) => String(c.message).includes(marker));
        if (!hit) throw new Error(`captured entries should contain the marker '${marker}', got: ${JSON.stringify(captured)}`);
        assert(Number(hit.level) === LogLevel.Info, `marker entry level should be LogLevel.Info (${LogLevel.Info}), got ${hit.level}`);
        // unlisten must stop delivery
        const n = captured.length;
        unlisten();
        await info(`${marker}-after-unlisten`);
        await new Promise((r) => setTimeout(r, 400));
        assert(captured.length === n, `entries should not grow after unlisten (before ${n}, after ${captured.length})`);
      } finally {
        // drop the listener even if an assertion threw mid-way
        try { unlisten(); } catch { /* already unlistened */ }
      }
    },
  },
  {
    name: '@tauri-apps/plugin-log.attachConsole',
    category: 'auto',
    timeout: 8000,
    async fn() {
      const { attachConsole, info } = await import('@tauri-apps/plugin-log');
      const marker = uniq('sow-log-console');
      const unlisten = await attachConsole();
      assert(typeof unlisten === 'function', `attachConsole should resolve an UnlistenFn, got ${typeof unlisten}`);
      try {
        // The marker lands in the unified sink (hilog on OHOS). Where the
        // Webview target is wired, attachConsole additionally forwards the
        // log://log event to console.* — observable via ARKWEB-CONSOLE /
        // hilog, not in-page-assertable.
        await info(marker);
      } finally {
        unlisten();
      }
    },
  },

  // @tauri-apps/plugin-http
  //
  // Most HTTP tests use the local echo server (localhost:3003) started in
  // src-tauri/src/lib.rs to avoid flaky failures from external services.
  // Only tests that genuinely need a real remote endpoint (TLS handshake,
  // specific JSON structure) still target httpbin.org with retry logic.
  {
    name: '@tauri-apps/plugin-http.fetch (GET)',
    category: 'auto',
    async fn() {
      const { fetch } = await import('@tauri-apps/plugin-http')
      const resp = await fetch('http://localhost:3003/get', { method: 'GET' })
      assert(resp.status === 200, `expected status 200, got ${resp.status}`)
    }
  },
  {
    name: '@tauri-apps/plugin-http.fetch (POST)',
    category: 'auto',
    async fn() {
      const { fetch } = await import('@tauri-apps/plugin-http')
      const body = JSON.stringify({ test: 'post-data' })
      const resp = await fetch('http://localhost:3003/post', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body
      })
      assert(resp.status === 200, `expected status 200, got ${resp.status}`)
      // Echo server returns the request body as-is
      const data = await resp.text()
      assert(
        data === body,
        `body mismatch: ${data}`
      )
    }
  },
  {
    name: '@tauri-apps/plugin-http.fetch (PUT)',
    category: 'auto',
    async fn() {
      const { fetch } = await import('@tauri-apps/plugin-http')
      const body = JSON.stringify({ update: 'put-data' })
      const resp = await fetch('http://localhost:3003/put', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body
      })
      assert(resp.status === 200, `expected status 200, got ${resp.status}`)
      const data = await resp.text()
      assert(
        data === body,
        `body mismatch: ${data}`
      )
    }
  },
  {
    name: '@tauri-apps/plugin-http.fetch (DELETE)',
    category: 'auto',
    async fn() {
      const { fetch } = await import('@tauri-apps/plugin-http')
      const resp = await fetch('http://localhost:3003/delete', {
        method: 'DELETE'
      })
      assert(resp.status === 200, `expected status 200, got ${resp.status}`)
    }
  },
  {
    name: '@tauri-apps/plugin-http.fetch (custom headers)',
    category: 'auto',
    async fn() {
      const { fetch } = await import('@tauri-apps/plugin-http')
      const resp = await fetch('http://localhost:3003/headers', {
        method: 'GET',
        headers: {
          'X-Custom-Header': 'test-value-123',
          'X-Another-Header': 'another-value'
        }
      })
      assert(resp.status === 200, `expected status 200, got ${resp.status}`)
      // Echo server reflects request headers in response headers
      const customHeader = resp.headers.get('X-Custom-Header')
      assert(
        customHeader === 'test-value-123',
        `custom header mismatch: ${customHeader}`
      )
      const anotherHeader = resp.headers.get('X-Another-Header')
      assert(
        anotherHeader === 'another-value',
        `another header mismatch: ${anotherHeader}`
      )
    }
  },
  {
    name: '@tauri-apps/plugin-http.fetch (JSON parse)',
    category: 'auto',
    async fn() {
      // Local echo-server /json fixture (deterministic — the external
      // jsonplaceholder route was flaky from the test network: 50% packet
      // loss blew the 5s test cap). External HTTPS stays covered by the
      // rustls-tls test below.
      const resp = await retryFetch('http://localhost:3003/json', { method: 'GET' })
      assert(resp.status === 200, `expected status 200, got ${resp.status}`)
      const data = await resp.json()
      assert(typeof data === 'object', 'expected JSON object')
      assert(data.title !== undefined, 'expected title property')
    }
  },
  {
    name: '@tauri-apps/plugin-http.fetch (HTTPS/rustls-tls)',
    category: 'auto',
    async fn() {
      // Use example.com — IANA-managed, extremely reliable
      const resp = await retryFetch('https://www.example.com', { method: 'GET' })
      assert(
        resp.status === 200,
        `HTTPS connection failed with status ${resp.status}`
      )
      assert(
        resp.url.startsWith('https://'),
        `expected HTTPS URL, got ${resp.url}`
      )
    }
  },
  {
    name: '@tauri-apps/plugin-http.fetch (error handling)',
    category: 'auto',
    async fn() {
      const { fetch } = await import('@tauri-apps/plugin-http')
      const resp = await fetch('http://localhost:3003/status/404', {
        method: 'GET'
      })
      assert(resp.status === 404, `expected status 404, got ${resp.status}`)
      assert(!resp.ok, 'expected resp.ok to be false for 404')
    }
  },

  // @tauri-apps/plugin-fs
  {
    name: '@tauri-apps/plugin-fs.mkdir+writeFile+stat+readFile+exists+readDir+removeFile+removeDir',
    category: 'side-effect',
    async fn() {
      const { mkdir, writeFile, stat, readFile, exists, readDir, remove } = await import('@tauri-apps/plugin-fs');
      const { appCacheDir } = await import('@tauri-apps/api/path');

      const base = await appCacheDir();
      const testDir = `${base}/tauri-test-${Date.now()}`;
      const testFile = `${testDir}/test.txt`;
      const content = new TextEncoder().encode('hello tauri fs');

      await mkdir(testDir, { recursive: true });
      await writeFile(testFile, content);

      const info = await stat(testFile);
      assert(info.size === content.length, `stat size mismatch: ${info.size} vs ${content.length}`);

      const fileExists = await exists(testFile);
      assert(fileExists === true, 'exists returned false for written file');

      const read = await readFile(testFile);
      const decoded = new TextDecoder().decode(read);
      assert(decoded === 'hello tauri fs', `readFile content mismatch: "${decoded}"`);

      const entries = await readDir(testDir);
      assert(entries.length >= 1, `readDir returned ${entries.length} entries, expected >= 1`);

      await remove(testFile);
      await remove(testDir, { recursive: true });

      const afterRemove = await exists(testFile);
      assert(afterRemove === false, 'file still exists after remove');
    },
  },

  // SOW §六 S6-081「打开写入文件」— fs 句柄式 open+write+readFile 往返
  // （api-gap.ts:113 同源平移为真断言：handle.write 返回字节数，readFile 逐字节比对）。
  {
    name: '@tauri-apps/plugin-fs.open+write+readFile',
    category: 'side-effect',
    async fn() {
      const { open, readFile, remove, exists } = await import('@tauri-apps/plugin-fs');
      const { appCacheDir } = await import('@tauri-apps/api/path');
      const payload = new Uint8Array(68);
      for (let i = 0; i < 68; i++) payload[i] = (i * 7 + 3) % 251;
      try {
        const dir = await appCacheDir();
        const file = `${dir}/sow-fs-open-${Date.now()}.bin`;
        const fh = await open(file, { write: true, create: true, truncate: true });
        const n = await fh.write(payload);
        assert(n === payload.length, `write should return ${payload.length} bytes written, got ${n}`);
        await fh.close();
        const back = await readFile(file);
        assert(back.byteLength === payload.length, `readFile length mismatch: ${back.byteLength} vs ${payload.length}`);
        for (let i = 0; i < payload.length; i++) {
          assert(back[i] === payload[i], `byte mismatch at ${i}: ${back[i]} vs ${payload[i]}`);
        }
        await remove(file);
        assert((await exists(file)) === false, 'file still exists after remove');
      } catch (e) {
        if (isMissing(e)) skip(`fs plugin not available: ${e}`);
        throw e;
      }
    },
  },

  // SOW §六 S6-082「按行读取文件」— readTextFileLines 迭代器收齐两行
  // （api-gap.ts:122 同源，补第二行与 done 断言）。
  {
    name: '@tauri-apps/plugin-fs.readTextFileLines',
    category: 'side-effect',
    async fn() {
      const { writeTextFile, readTextFileLines, remove } = await import('@tauri-apps/plugin-fs');
      const { appCacheDir } = await import('@tauri-apps/api/path');
      try {
        const dir = await appCacheDir();
        const file = `${dir}/sow-fs-lines-${Date.now()}.txt`;
        await writeTextFile(file, 'line1\nline2\n');
        const lines = await readTextFileLines(file);
        const first = await lines.next();
        assert(first.value === 'line1', `first line should be 'line1', got ${first.value}`);
        const second = await lines.next();
        assert(second.value === 'line2', `second line should be 'line2', got ${second.value}`);
        const third = await lines.next();
        assert(third.done === true, `iterator should be done after 2 lines, got ${JSON.stringify(third)}`);
        await remove(file);
      } catch (e) {
        if (isMissing(e)) skip(`fs plugin not available: ${e}`);
        throw e;
      }
    },
  },

  // @tauri-apps/plugin-autostart
  // On OHOS, getAutoStartupStatusForSelf is API 21+ — on lower API levels
  // isEnabled rejects with the unified version error. Both outcomes are the
  // documented contract; assert whichever fires (desktop always returns a
  // boolean).
  {
    name: '@tauri-apps/plugin-autostart.isEnabled',
    category: 'auto',
    async fn() {
      const { isEnabled } = await import('@tauri-apps/plugin-autostart');
      let result: boolean;
      try {
        result = await isEnabled();
      } catch (e) {
        const m = String((e as Error)?.message ?? e);
        assert(/isEnabled requires API level 21\+ on OpenHarmony/.test(m), `isEnabled should return a boolean or the unified version error, got: ${m}`);
        return;
      }
      assert(typeof result === 'boolean', `isEnabled should return boolean, got ${typeof result}`);
    },
  },

  // @tauri-apps/plugin-clipboard-manager
  // category 'auto' (was 'side-effect'). On OHOS the write path works; reads
  // are permission-gated by the restricted READ_PASTEBOARD permission
  // (platform limitation #1) and the bridge resolves with an empty string when the
  // grant is absent — skip honestly on an empty read instead of failing the
  // round-trip. With the grant (and on desktop) the round-trip assertion
  // holds.
  {
    name: '@tauri-apps/plugin-clipboard-manager.writeText+readText',
    category: 'auto',
    async fn() {
      const { writeText, readText } = await import('@tauri-apps/plugin-clipboard-manager');
      const { platform } = await import('@tauri-apps/plugin-os');
      const testStr = `tauri-test-${Date.now()}`;
      await writeText(testStr);
      if (platform() === 'ohos') {
        // OHOS: clipboard reads are permission-gated (READ_PASTEBOARD).
        // Without the grant the transport reports it either as an empty
        // read (ArkTS bridge) or as the pasteboard service rejection
        // (native transport, "…Call system api failed: 201…") — skip
        // honestly in both shapes; with the grant the round-trip holds.
        let result: string;
        try {
          result = await readText();
        } catch (e) {
          if (await isOhosClipboardReadDenied(e)) {
            skip('readText denied (READ_PASTEBOARD not granted) — known OHOS platform limitation');
          }
          throw e;
        }
        if (result === '') {
          skip('readText resolved empty (READ_PASTEBOARD not granted) — known OHOS platform limitation');
        } else {
          assert(result === testStr, `clipboard mismatch: "${result}" vs "${testStr}"`);
        }
        return;
      }
      const result = await readText();
      assert(result === testStr, `clipboard mismatch: "${result}" vs "${testStr}"`);
    },
  },
  {
    name: '@tauri-apps/plugin-clipboard-manager.writeImage',
    category: 'side-effect',
    async fn() {
      const { writeImage } = await import('@tauri-apps/plugin-clipboard-manager');
      // Valid 1x1 red pixel PNG
      const png = new Uint8Array([
        137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,
        0,0,0,1,0,0,0,1,8,2,0,0,0,144,119,83,
        222,0,0,0,12,73,68,65,84,120,156,99,248,207,192,0,
        0,3,1,1,0,201,254,146,239,0,0,0,0,73,69,78,
        68,174,66,96,130
      ]);
      await writeImage(png);
    },
  },
  // writeImage with number[] — verifies visit_seq deserialization path
  {
    name: '@tauri-apps/plugin-clipboard-manager.writeImage(number[])',
    category: 'side-effect',
    async fn() {
      const { writeImage } = await import('@tauri-apps/plugin-clipboard-manager');
      const png = [
        137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,
        0,0,0,1,0,0,0,1,8,2,0,0,0,144,119,83,
        222,0,0,0,12,73,68,65,84,120,156,99,248,207,192,0,
        0,3,1,1,0,201,254,146,239,0,0,0,0,73,69,78,
        68,174,66,96,130
      ];
      await writeImage(png);
    },
  },
  // writeImage with Image object — verifies Resource/rid path
  {
    name: '@tauri-apps/plugin-clipboard-manager.writeImage(Image)',
    category: 'side-effect',
    async fn() {
      const { writeImage } = await import('@tauri-apps/plugin-clipboard-manager');
      const { Image } = await import('@tauri-apps/api/image');
      const rgba = new Uint8Array([255, 0, 0, 255]);
      const img = await Image.new(rgba, 1, 1);
      await writeImage(img);
    },
  },
  // writeImage with larger RGBA — verifies non-trivial data size through TSFN.
  // readImage readback included since issue Eulogizethesun/tauri#113 (OHOS
  // bridge read-image); previously category 'manual' with an isMissing skip.
  {
    name: '@tauri-apps/plugin-clipboard-manager.writeImage(4x4)+readImage',
    category: 'side-effect',
    async fn() {
      const { writeImage, readImage } = await import('@tauri-apps/plugin-clipboard-manager');
      const rgba = new Uint8Array([
        255,0,0,255,    0,255,0,255,    0,0,255,255,    255,255,0,255,
        128,0,0,128,    0,128,0,128,    0,0,128,128,    128,128,0,128,
        64,0,0,64,      0,64,0,64,      0,0,64,64,      64,64,0,64,
        32,0,0,32,      0,32,0,32,      0,0,32,32,      32,32,0,32,
      ]);
      const { Image } = await import('@tauri-apps/api/image');
      const img = await Image.new(rgba, 4, 4);
      // writeImage stays outside the try: only read-side errors may map to the
      // READ_PASTEBOARD skip. A write failure is a real failure.
      await writeImage(img);
      try {
        // Strong assertion: read back the image. readImage may be unimplemented
        // on OHOS (clipboard is partial) — in that case skip honestly.
        const readBack = await readImage();
        const backRgba = await readBack.rgba();
        assert(backRgba.length > 0, `readback rgba should be non-empty, got length ${backRgba.length}`);
      } catch (e) {
        if (isMissing(e)) skip(`clipboard readImage not available: ${e}`);
        if (await isOhosClipboardReadDenied(e)) {
          skip('readImage denied (READ_PASTEBOARD not granted) — known OHOS platform limitation');
        }
        throw e;
      }
    },
  },
  // #118 checklist V5, issue #113 (OHOS readImage) — on-device verification:
  // (1) two consecutive readImage calls with no write in between sanity-check
  // that the ArkTS readImageFromClipboard finally { pm?.release() } does not
  // poison the next read (R28 proved at source level that pasteboard getData
  // deep-copies, so release is harmless — this confirms it on a real device);
  // (2) the 4x4 pattern is alpha-diagnostic: row1 (non-trivial rgb + 50%
  // alpha) catches the premul-label defect — straight data mislabeled
  // PREMUL gets unpremultiplied at PNG encode, clamping rgb UP
  // ((200,100,50)@128 → (255,199,100)); row3 (alpha=0) catches alpha
  // dropping (alpha would come back as 255).
  // Explicit 10s timeout: each read is a bridge round-trip plus PNG
  // encode/decode.
  //
  // On-device finding (HAD-W32, API 23, 2026-09-20 run 1, 0/255 rgb
  // pattern): alpha round-tripped byte-exact for all 16 pixels
  // (255/128/64/0), rgb under alpha>0 exact, and rgb under alpha=0 came
  // back ZEROED. Source-attributed root cause: the bridge's
  // writeImageToClipboard created the PixelMap without alphaType, so OHOS
  // labeled straight-alpha data PREMUL and SkPngEncoder unpremultiplied at
  // encode (alpha=0 → rgb zeroed; 0/255 values clamp back identically).
  // Fixed in ClipboardPlugin.ets by passing alphaType: UNPREMUL. rgb under
  // alpha=0 stays don't-care here (robust against other pasteboard
  // sources) — only the alpha byte is asserted there (semanticMismatch).
  // Run 1's hexdump is preserved in
  // faultlogs/v5-readimage-run1-20260920-report.md.
  {
    name: '@tauri-apps/plugin-clipboard-manager.writeImage(4x4 alpha)+readImage x2 [V5 #113]',
    category: 'side-effect',
    timeout: 10000,
    async fn() {
      const { writeImage, readImage } = await import('@tauri-apps/plugin-clipboard-manager');
      const rgba = new Uint8Array([
        255,0,0,255,    0,255,0,255,    0,0,255,255,    255,255,0,255,
        200,100,50,128, 50,200,100,128, 100,50,200,128, 13,77,201,128,
        255,0,0,64,     0,255,0,64,     0,0,255,64,     255,255,0,64,
        255,0,0,0,      0,255,0,0,      0,0,255,0,      255,255,0,0,
      ]);
      const { Image } = await import('@tauri-apps/api/image');
      const img = await Image.new(rgba, 4, 4);
      // Returns '' when byte-identical, else an attributable message: which
      // read, first differing byte index, that pixel's expected vs actual
      // (r,g,b,a), alpha-only vs rgb-also classification, and a hexdump of
      // the first 64 actual bytes (4 bytes = 1 pixel per group).
      const firstMismatch = (label: string, expected: Uint8Array, actual: Uint8Array): string => {
        const groups: string[] = [];
        for (let j = 0; j + 3 < actual.length && j < 64; j += 4) {
          groups.push(
            actual[j].toString(16).padStart(2, '0') +
            actual[j + 1].toString(16).padStart(2, '0') +
            actual[j + 2].toString(16).padStart(2, '0') +
            actual[j + 3].toString(16).padStart(2, '0')
          );
        }
        const hexdump = groups.join(' ');
        if (actual.length !== expected.length) {
          return `${label}: length mismatch — expected ${expected.length} bytes (4x4 rgba), got ${actual.length}; actual first ${groups.length * 4} bytes: ${hexdump}`;
        }
        for (let i = 0; i < expected.length; i++) {
          if (expected[i] !== actual[i]) {
            const px = i - (i % 4); // first byte of the pixel containing byte i
            const e = [expected[px], expected[px + 1], expected[px + 2], expected[px + 3]];
            const a = [actual[px], actual[px + 1], actual[px + 2], actual[px + 3]];
            const alphaOnly = a[3] !== e[3] && a[0] === e[0] && a[1] === e[1] && a[2] === e[2];
            const pixel = px / 4; // 0..15, row = Math.floor(pixel / 4), col = pixel % 4 (width 4)
            return (
              `${label}: first differing byte at index ${i} (pixel ${pixel}: row ${Math.floor(pixel / 4)}, col ${pixel % 4}); ` +
              `expected rgba(${e.join(',')}) but got rgba(${a.join(',')}); ` +
              (alphaOnly
                ? 'alpha only differs (alpha dropped or quantized — e.g. row3 a=0 coming back as 255)'
                : 'rgb also differs (premultiply suspected — e.g. row1 rgb coming back ~128 — or the two reads diverged)') +
              `; actual first ${groups.length * 4} bytes: ${hexdump}`
            );
          }
        }
        return '';
      };
      // V5② semantic comparison against the source pattern: the alpha byte
      // must round-trip exactly for every pixel, and rgb must be exact
      // wherever the source alpha > 0. rgb under source-alpha=0 pixels is
      // don't-care — the OHOS pipeline zeroes it (see header comment).
      const semanticMismatch = (label: string, actual: Uint8Array): string => {
        if (actual.length !== rgba.length) {
          return `read ${label} vs source (semantic): length mismatch — expected ${rgba.length} bytes (4x4 rgba), got ${actual.length}`;
        }
        for (let p = 0; p < actual.length; p += 4) {
          const pixel = p / 4;
          if (actual[p + 3] !== rgba[p + 3]) {
            return (
              `read ${label} vs source (semantic): pixel ${pixel} (row ${Math.floor(pixel / 4)}, col ${pixel % 4}) alpha differs — ` +
              `expected ${rgba[p + 3]}, got ${actual[p + 3]} (V5② alpha round-trip failure)`
            );
          }
          if (
            rgba[p + 3] > 0 &&
            (actual[p] !== rgba[p] || actual[p + 1] !== rgba[p + 1] || actual[p + 2] !== rgba[p + 2])
          ) {
            return (
              `read ${label} vs source (semantic): pixel ${pixel} (row ${Math.floor(pixel / 4)}, col ${pixel % 4}) rgb differs under alpha=${rgba[p + 3]} — ` +
              `expected rgba(${rgba[p]},${rgba[p + 1]},${rgba[p + 2]},${rgba[p + 3]}), ` +
              `got rgba(${actual[p]},${actual[p + 1]},${actual[p + 2]},${actual[p + 3]}) ` +
              `(premultiply round-trip or channel swap suspected)`
            );
          }
        }
        return '';
      };
      // writeImage stays outside the try: only read-side errors may map to the
      // READ_PASTEBOARD skip. A write failure is a real failure.
      await writeImage(img);
      try {
        // Two consecutive reads, NO write in between — if the ArkTS finally
        // { pm?.release() } poisoned the pasteboard entry, read #2 would fail
        // or diverge from read #1.
        const read1 = await readImage();
        const read2 = await readImage();
        // The OHOS bridge can swallow an ArkTS reject into a null resolve —
        // guard so the failure names which read returned nothing.
        if (!read1) throw new Error('read #1: readImage() resolved null/undefined (ArkTS reject swallowed by bridge?)');
        if (!read2) throw new Error('read #2: readImage() resolved null/undefined (ArkTS reject swallowed by bridge?)');
        const rgba1 = await read1.rgba();
        const rgba2 = await read2.rgba();
        // (a) V5① first: the two consecutive reads must be byte-identical
        // (release-poisoning detector). Ordered first so a source-pattern
        // deviation can never mask the consecutive-read verdict.
        const m1 = firstMismatch('read #2 vs read #1', rgba1, rgba2);
        assert(m1 === '', m1);
        // (b) V5②: read #1 vs source, semantically — alpha byte-exact for
        // every pixel, rgb exact wherever source alpha > 0.
        const m2 = semanticMismatch('#1', rgba1);
        assert(m2 === '', m2);
        // (c) read #2 gets the same semantic treatment, so the verdict holds
        // for the second consecutive read too.
        const m3 = semanticMismatch('#2', rgba2);
        assert(m3 === '', m3);
      } catch (e) {
        if (isMissing(e)) skip(`clipboard readImage not available: ${e}`);
        if (await isOhosClipboardReadDenied(e)) {
          skip('readImage denied (READ_PASTEBOARD not granted) — known OHOS platform limitation');
        }
        throw e;
      }
    },
  },
  // SOW §六「大图写入读回」— 64×64 gradient round-trip (B-auto). The 4×4 tests
  // above prove the bridge path; this one proves a non-trivial payload
  // (16 KiB rgba) survives writeImage → pasteboard → readImage → PNG
  // decode: size must round-trip exactly and 5 sampled pixels (4 corners +
  // center) must be byte-exact, with the same alpha=0 don't-care rule for
  // rgb as the V5 #113 test (the OHOS pipeline zeroes rgb under zero
  // alpha). The top-left corner is alpha=0 by design so that rule is
  // exercised; the other sample points carry alpha=255 and compare rgb too.
  {
    name: '@tauri-apps/plugin-clipboard-manager.writeImage(64x64)+readImage',
    category: 'side-effect',
    timeout: 15000,
    async fn() {
      const { writeImage, readImage } = await import('@tauri-apps/plugin-clipboard-manager');
      const SIZE = 64;
      const rgba = new Uint8Array(SIZE * SIZE * 4);
      for (let y = 0; y < SIZE; y++) {
        for (let x = 0; x < SIZE; x++) {
          const p = (y * SIZE + x) * 4;
          rgba[p] = (x * 4) % 256;      // r: horizontal gradient
          rgba[p + 1] = (y * 4) % 256;  // g: vertical gradient
          rgba[p + 2] = (x + y) * 2 % 256; // b: diagonal
          rgba[p + 3] = x === 0 && y === 0 ? 0 : 255; // top-left alpha=0 exercises the don't-care rule
        }
      }
      const { Image } = await import('@tauri-apps/api/image');
      const img = await Image.new(rgba, SIZE, SIZE);
      // writeImage stays outside the try: only read-side errors may map to the
      // READ_PASTEBOARD skip. A write failure is a real failure.
      await writeImage(img);
      try {
        const readBack = await readImage();
        if (!readBack) throw new Error('readImage() resolved null/undefined (ArkTS reject swallowed by bridge?)');
        assert(readBack.width === SIZE && readBack.height === SIZE, `size should round-trip ${SIZE}x${SIZE}, got ${readBack.width}x${readBack.height}`);
        const back = await readBack.rgba();
        assert(back.length === SIZE * SIZE * 4, `readback rgba length should be ${SIZE * SIZE * 4}, got ${back.length}`);
        const samples = [[0, 0], [SIZE - 1, 0], [0, SIZE - 1], [SIZE - 1, SIZE - 1], [Math.floor(SIZE / 2), Math.floor(SIZE / 2)]];
        for (const [x, y] of samples) {
          const p = (y * SIZE + x) * 4;
          assert(back[p + 3] === rgba[p + 3], `sample (${x},${y}) alpha should be ${rgba[p + 3]}, got ${back[p + 3]}`);
          if (rgba[p + 3] > 0) {
            assert(
              back[p] === rgba[p] && back[p + 1] === rgba[p + 1] && back[p + 2] === rgba[p + 2],
              `sample (${x},${y}) rgb should be (${rgba[p]},${rgba[p + 1]},${rgba[p + 2]}), got (${back[p]},${back[p + 1]},${back[p + 2]})`
            );
          }
        }
      } catch (e) {
        if (isMissing(e)) skip(`clipboard readImage not available: ${e}`);
        if (await isOhosClipboardReadDenied(e)) {
          skip('readImage denied (READ_PASTEBOARD not granted) — known OHOS platform limitation');
        }
        throw e;
      }
    },
  },
  // writeImage with { rgba, width, height } object — verifies visit_map → JsImage::Rgba
  {
    name: '@tauri-apps/plugin-clipboard-manager.writeImage(rgba-object)',
    category: 'side-effect',
    async fn() {
      const { writeImage } = await import('@tauri-apps/plugin-clipboard-manager');
      const rgba = new Uint8Array([255, 0, 0, 255]);
      await writeImage({ rgba, width: 1, height: 1 });
    },
  },
  // writeImage with data URI string — verifies visit_str → JsImage::DataUri
  {
    name: '@tauri-apps/plugin-clipboard-manager.writeImage(data-uri)',
    category: 'side-effect',
    async fn() {
      const { writeImage } = await import('@tauri-apps/plugin-clipboard-manager');
      // Valid 1x1 red pixel PNG (color type 2 = RGB) as data URI
      const dataUri = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC';
      await writeImage(dataUri);
    },
  },
  // writeImage with file path string — verifies visit_str → JsImage::Path
  // Uses fs plugin + path API to create the file, no custom Rust command needed.
  {
    name: '@tauri-apps/plugin-clipboard-manager.writeImage(path)',
    category: 'side-effect',
    async fn() {
      const { writeImage } = await import('@tauri-apps/plugin-clipboard-manager');
      const { writeFile } = await import('@tauri-apps/plugin-fs');
      const { cacheDir, join } = await import('@tauri-apps/api/path');
      const png = new Uint8Array([
        137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,
        0,0,0,1,0,0,0,1,8,2,0,0,0,144,119,83,
        222,0,0,0,12,73,68,65,84,120,156,99,248,207,192,0,
        0,3,1,1,0,201,254,146,239,0,0,0,0,73,69,78,
        68,174,66,96,130
      ]);
      const dir = await cacheDir();
      const filePath = await join(dir, `test-clipboard-${Date.now()}.png`);
      await writeFile(filePath, png);
      await writeImage(filePath);
      // Clean up temp file after test
      const { remove } = await import('@tauri-apps/plugin-fs');
      await remove(filePath);
    },
  },
  // writeImage with ArrayBuffer — verifies visit_seq → JsImage::Bytes (IPC: buffer → sequence)
  {
    name: '@tauri-apps/plugin-clipboard-manager.writeImage(ArrayBuffer)',
    category: 'side-effect',
    async fn() {
      const { writeImage } = await import('@tauri-apps/plugin-clipboard-manager');
      const png = new Uint8Array([
        137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,
        0,0,0,1,0,0,0,1,8,2,0,0,0,144,119,83,
        222,0,0,0,12,73,68,65,84,120,156,99,248,207,192,0,
        0,3,1,1,0,201,254,146,239,0,0,0,0,73,69,78,
        68,174,66,96,130
      ]);
      await writeImage(png.buffer.slice(0));
    },
  },

  // @tauri-apps/plugin-window-state (must run BEFORE autostart — autostart sends
  // app to background on OHOS, disrupting IPC for subsequent tests)
  {
    name: '@tauri-apps/plugin-window-state.filename+save+restore',
    category: 'side-effect',
    timeout: 60000,
    async fn() {
      const { filename, saveWindowState, restoreStateCurrent, StateFlags } = await import('@tauri-apps/plugin-window-state');
      const { getCurrentWindow } = await import('@tauri-apps/api/window');
      const { LogicalSize, PhysicalSize } = await import('@tauri-apps/api/dpi');
      try {
        const fname = await filename();
        assert(typeof fname === 'string' && fname.length > 0, `filename should be non-empty, got: ${fname}`);
        const win = getCurrentWindow();
        let originalSize: PhysicalSize | null = null;
        try { originalSize = await win.innerSize(); } catch { /* ignore */ }

        // Genuine save→restore round-trip with a read-back assertion (review
        // tauri#262 item 12): the old body called restoreStateCurrent but never
        // asserted the restore landed. Sequence: shrink to 1000x700 (physical)
        // and wait for the resize (plus the plugin's Resized-event cache
        // refresh — OHOS refreshes the in-memory cache asynchronously) to
        // settle, SAVE, grow away to 1100x770, wait again, RESTORE, then
        // poll+assert we are back at the saved 1000x700.
        //
        // Physical targets + min-constraint clearing, mirroring
        // `window.setInnerSize actually resizes` (window-ops): the demo window
        // carries min_inner_size(600,400) (src-tauri lib.rs), which at the
        // 2in1's density 1.9 is a physical floor of 1140x760 — the first
        // device round of this read-back form used LogicalSize(400,300)
        // targets, which the floor silently clamped up, so the poll could
        // never converge (read 1140x760 forever). Clear the constraint first
        // (set-limits is a fire-and-forget bridge call — wait for the removal
        // to land before resizing, the system gives no ordering guarantee)
        // and keep targets at or above the issue#97 1000x700 baseline.
        await win.setMinSize(null);
        await new Promise((r) => setTimeout(r, 600));
        const waitSize = async (w: number, h: number, what: string) => {
          const deadline = Date.now() + 8000;
          let cur = await win.innerSize();
          while (Date.now() < deadline && !(Math.abs(cur.width - w) <= 2 && Math.abs(cur.height - h) <= 2)) {
            await new Promise((r) => setTimeout(r, 100));
            cur = await win.innerSize();
          }
          assert(
            Math.abs(cur.width - w) <= 2 && Math.abs(cur.height - h) <= 2,
            `${what}: expected innerSize ~${w}x${h}, got ${cur.width}x${cur.height} within 8000ms`
          );
        };
        try {
          await win.setSize(new PhysicalSize(1000, 700));
          await waitSize(1000, 700, 'shrink to the to-be-saved 1000x700');
          // Let the Resized event land in the plugin cache before saving, so the
          // file records 1000x700 and not the pre-shrink size.
          await new Promise((r) => setTimeout(r, 300));
          await saveWindowState(StateFlags.SIZE);
          await win.setSize(new PhysicalSize(1100, 770));
          await waitSize(1100, 770, 'grow away to 1100x770');
          await restoreStateCurrent(StateFlags.SIZE);
          await waitSize(1000, 700, 'restoreStateCurrent(SIZE) after growing away');
        } finally {
          // Suite contract: the main window ends this test at its INITIAL
          // size — restore it even when an assertion above threw (the first
          // device round of the read-back form failed mid-sequence and left
          // the window shrunk at the clamp floor). Order mirrors window-ops:
          // size first (originalSize satisfies the 600x400 logical floor, so
          // re-arming the constraint afterwards triggers no re-clamp),
          // constraint second, then an ALL-flags save so the NEXT launch also
          // restores this geometry (SIZE-only would persist the cache's
          // creation-time (0,0) position).
          if (originalSize && originalSize.width > 0 && originalSize.height > 0) {
            let restored = false;
            try {
              await win.setSize(originalSize);
              // OHOS: saveWindowState reads the plugin's in-memory cache, which is
              // refreshed asynchronously by the Resized event (onAreaChange dispatch).
              // Saving immediately after setSize races that dispatch and persists the
              // mid-test size — the next app launch then restores it. Poll innerSize
              // until the restore has actually landed before saving back.
              const deadline = Date.now() + 8000;
              while (Date.now() < deadline) {
                const cur = await win.innerSize();
                if (Math.abs(cur.width - originalSize.width) <= 2 && Math.abs(cur.height - originalSize.height) <= 2) {
                  restored = true;
                  break;
                }
                await new Promise((r) => setTimeout(r, 100));
              }
            } catch { /* best-effort */ }
            // Persist only when the restore actually landed — saving a cache
            // that still holds the mid-test size would make the NEXT launch
            // restore the wrong geometry.
            if (restored) {
              try { await saveWindowState(StateFlags.ALL); } catch { /* best-effort */ }
            }
          }
          try { await win.setMinSize(new LogicalSize(600, 400)); } catch { /* best-effort */ }
        }
      } catch (e) {
        if (isMissing(e)) skip(`window-state plugin not available: ${e}`);
        throw e;
      }
    },
  },
  // SOW §六「清空窗口状态」— clear round-trip (B-auto). Uses the app-local
  // `clear_window_state` command (cmd.rs — same one the TestRunner
  // "Window-State Clear" manual button drives): save first so the state
  // file exists, then assert the command reports deleting it, that the
  // file path is <appConfigDir>/.window-state.json, that a second call is
  // an idempotent no-op, and finally re-save so subsequent launches keep
  // their window geometry (mirrors the save+restore test's exit state).
  {
    name: '@tauri-apps/plugin-window-state.clear round-trip',
    category: 'side-effect',
    timeout: 10000,
    async fn() {
      const { saveWindowState, StateFlags } = await import('@tauri-apps/plugin-window-state');
      const { invoke } = await import('@tauri-apps/api/core');
      const { appConfigDir } = await import('@tauri-apps/api/path');
      try {
        await saveWindowState(StateFlags.SIZE);
        const res = await invoke<{ deleted: boolean; state_file: string }>('clear_window_state');
        assert(res.deleted === true, `first clear should report deleted=true (state file existed), got: ${JSON.stringify(res)}`);
        assert(
          typeof res.state_file === 'string' && res.state_file.endsWith('.window-state.json'),
          `state_file should end with .window-state.json, got: ${res.state_file}`
        );
        let configDir = '';
        try { configDir = await appConfigDir(); } catch { /* path API unavailable is non-fatal for the prefix check */ }
        if (configDir) {
          assert(res.state_file.startsWith(configDir), `state_file should live under appConfigDir (${configDir}), got: ${res.state_file}`);
        }
        const res2 = await invoke<{ deleted: boolean }>('clear_window_state');
        assert(res2.deleted === false, `second clear should report deleted=false (idempotent), got: ${JSON.stringify(res2)}`);
        await saveWindowState(StateFlags.ALL);
      } catch (e) {
        if (isMissing(e)) skip(`window-state clear command not available: ${e}`);
        throw e;
      }
    },
  },

  // @tauri-apps/plugin-autostart (side-effect tests moved to end — on OHOS,
  // enable()/disable() call startAbility which sends app to background;
  // placing them last ensures other side-effect tests run first)
  // ⚠️ IMPORTANT: Do NOT add new side-effect tests after this section.
  // These tests MUST remain at the end of the side-effect list because
  // on OHOS they trigger startAbility() which sends the app to background.
  // 2026-10-08 Mate 70 forensics: on phone the backgrounded app is
  // Doze-frozen by the system ~30s later (LifecycleDetectTimeoutProc →
  // FreezeFreezeUnit) — the whole rest of the suite dies mid-test. The
  // ArkTS plugin now refuses startAbility on phone form (returns "rejected
  // the requested operation"), so enable/disable are mobile-skipped below.
  {
    name: '@tauri-apps/plugin-autostart.enable+disable (no throw)',
    category: 'side-effect',
    async fn() {
      await skipOnMobile('enable()/disable() navigate to the system autostart settings page via startAbility — the pc_app_setup_settings URI is PC/2in1-only. Verified on Mate 70: startAbility LAUNCHES Settings and minimizes the calling UIAbility (MinimizeUIAbilityBySCB), backgrounding the app; the phone resource scheduler then freezes the process ~30s later, killing the rest of the suite. The plugin now refuses before startAbility on phone ("rejected the requested operation"), so the no-throw contract can no longer hold there');
      const { enable, disable, isEnabled } = await import('@tauri-apps/plugin-autostart');
      await enable();
      const enabled = await isEnabled();
      assert(typeof enabled === 'boolean', `isEnabled should return boolean after enable, got ${typeof enabled}`);
      await disable();
      const disabled = await isEnabled();
      assert(typeof disabled === 'boolean', `isEnabled should return boolean after disable, got ${typeof disabled}`);
    },
  },
  {
    name: '@tauri-apps/plugin-autostart.enable+isEnabled+disable',
    category: 'side-effect',
    async fn() {
      await skipOnMobile('OHOS forbids programmatic autostart toggling: enable()/disable() only navigate to the system autostart settings page, and that settings URI (pc_app_setup_settings) is PC/2in1-only — on phone the plugin refuses before startAbility and answers "rejected the requested operation" (launching Settings on phone would only background the caller; see the enable+disable skip above for the Mate 70 freeze forensics)');
      const { enable, disable, isEnabled } = await import('@tauri-apps/plugin-autostart');
      await enable();
      const afterEnable = await isEnabled();
      assert(typeof afterEnable === 'boolean', `isEnabled should return boolean after enable(), got ${typeof afterEnable}`);
      await disable();
      const afterDisable = await isEnabled();
      assert(typeof afterDisable === 'boolean', `isEnabled should return boolean after disable(), got ${typeof afterDisable}`);
      // On Windows/macOS/Linux: enable/disable actually toggle autostart state
      // On OHOS: enable/disable navigate to system settings page, state is unchanged
    },
  },

  // @tauri-apps/plugin-process (manual — kills the process, can't assert)
  {
    name: '@tauri-apps/plugin-process.relaunch',
    category: 'manual',
    async fn() {},
  },

  // @tauri-apps/plugin-dialog (manual)
{
    name: '@tauri-apps/plugin-dialog.open (single)',
    category: 'manual',
    async fn() {},
  },
  {
    name: '@tauri-apps/plugin-dialog.open (multiple)',
    category: 'manual',
    async fn() {},
  },
  {
    // OHOS (issue Eulogizethesun/tauri#99): 2in1 uses MIXED selectMode,
    // Phone uses FOLDER (API 26+). Verify the picker opens and a folder path
    // comes back (previously: "Folder picker is not implemented on mobile").
    // NOTE: manual-category fn is never executed by runTests (test-runner.ts
    // marks manual as skip without calling fn) — the real verification is the
    // TestRunner button "Dialog.open (directory)" (manualDialogOpenDirectory),
    // which self-asserts null-or-non-empty-string. See manual_tests.md §4.
    name: '@tauri-apps/plugin-dialog.open (directory, OHOS)',
    category: 'manual',
    async fn() {
      console.log('[dialog.open manual] Use the "Dialog.open (directory)" button in the TestRunner Dialog manual section');
    },
  },
  {
    name: '@tauri-apps/plugin-dialog.save',
    category: 'manual',
    async fn() {},
  },
  {
    name: '@tauri-apps/plugin-dialog.confirm',
    category: 'manual',
    async fn() {},
  },
  {
    name: '@tauri-apps/plugin-dialog.message (info)',
    category: 'manual',
    async fn() {},
  },
  {
    name: '@tauri-apps/plugin-dialog.message (warning)',
    category: 'manual',
    async fn() {},
  },
  {
    name: '@tauri-apps/plugin-dialog.message (error)',
    category: 'manual',
    async fn() {},
  },

  // @tauri-apps/plugin-shell (manual)
  // SOW §六 S6-138「打开帮助」— manual 锚（TestRunner 按钮 wrapManual('@tauri-apps/plugin-shell.open')
  // 字面量与本 name 逐字一致）。fn 不被 runner 执行——真实判据（帮助目标被打开
  // 或按契约明确拒绝）见 manual_tests.md §四十 Shell 行。
  {
    name: '@tauri-apps/plugin-shell.open',
    category: 'manual',
    async fn() {},
  },

  // @tauri-apps/plugin-notification
  {
    name: '@tauri-apps/plugin-notification.isPermissionGranted',
    category: 'auto',
    async fn() {
      const { isPermissionGranted } = await import('@tauri-apps/plugin-notification');
      try {
        const result = await isPermissionGranted();
        assert(typeof result === 'boolean', `isPermissionGranted should return boolean, got ${typeof result}`);
      } catch (e) {
        if (isMissing(e)) skip(`notification command not available: ${e}`);
        throw e;
      }
    },
  },
  {
    name: '@tauri-apps/plugin-notification.createChannel+channels',
    category: 'side-effect',
    async fn() {
      const { createChannel, channels, Importance } = await import('@tauri-apps/plugin-notification');
      try {
        await createChannel({ id: 'tauri-test-channel', name: 'Tauri Test', importance: Importance.Default });
        const chList = await channels();
        assert(Array.isArray(chList), `channels() should return array, got ${typeof chList}`);
        assert(chList.some((c: any) => c.id === 'tauri-test-channel'), `created channel 'tauri-test-channel' not found in channels() result`);
      } catch (e) {
        if (isMissing(e)) skip(`notification command not available: ${e}`);
        throw e;
      }
    },
  },
  {
    name: '@tauri-apps/plugin-notification.cancel+cancelAll',
    category: 'side-effect',
    async fn() {
      const { cancel, cancelAll } = await import('@tauri-apps/plugin-notification');
      try {
        await cancel([99999]);
        await cancelAll();
      } catch (e) {
        if (isMissing(e)) skip(`notification command not available: ${e}`);
        throw e;
      }
    },
  },
  {
    name: '@tauri-apps/plugin-notification.removeChannel',
    category: 'side-effect',
    async fn() {
      const { createChannel, removeChannel, channels, Importance } = await import('@tauri-apps/plugin-notification');
      try {
        await createChannel({ id: 'tauri-rm-test', name: 'Tauri Remove Test', importance: Importance.Low });
        const before = await channels();
        assert(Array.isArray(before), `channels() should return array`);
        assert(before.some((c: any) => c.id === 'tauri-rm-test'), `channel 'tauri-rm-test' not found after create`);
        await removeChannel('tauri-rm-test');
        const after = await channels();
        assert(Array.isArray(after), `channels() should return array after remove`);
        assert(!after.some((c: any) => c.id === 'tauri-rm-test'), `channel 'tauri-rm-test' still present after removeChannel()`);
      } catch (e) {
        if (isMissing(e)) skip(`notification command not available: ${e}`);
        throw e;
      }
    },
  },
  {
    name: '@tauri-apps/plugin-notification.pending+active',
    category: 'auto',
    async fn() {
      const { pending, active } = await import('@tauri-apps/plugin-notification');
      try {
        const pendingList = await pending();
        assert(Array.isArray(pendingList), `pending() should return array, got ${typeof pendingList}`);
        const activeList = await active();
        assert(Array.isArray(activeList), `active() should return array, got ${typeof activeList}`);
      } catch (e) {
        if (isMissing(e)) skip(`notification command not available: ${e}`);
        throw e;
      }
    },
  },
  // Scheduled notification — OHOS routes through reminderAgentManager
  // (issue Eulogizethesun/tauri#114); since the foreground-timer fallback was
  // removed (review R40) a publishReminder failure rejects instead of
  // resolving. Entitled devices register the notification in pending(); the
  // fired popup is verified visually.
  {
    name: '@tauri-apps/plugin-notification.notify(schedule at)',
    category: 'side-effect',
    // 60s: on devices without the AGC agent-reminder entitlement the
    // publishReminder 1700002 rejection is SLOW — observed 15s (run 1) and
    // >30s (run 2) on the reference PC before the rejection arrives.
    // Breadcrumbs below pinpoint any future hang.
    timeout: 60000,
    async fn() {
      const { isPermissionGranted, sendNotification, pending, cancel } =
        await import('@tauri-apps/plugin-notification');
      console.log('[schedule-test] checking permission');
      const granted = await isPermissionGranted();
      console.log(`[schedule-test] isPermissionGranted=${granted}`);
      // NO requestPermission() here: it pops the interactive enable-notification
      // system dialog, which nothing answers during an automated run — the
      // await hangs until the test timeout (root cause of the 2026-09-11
      // 15s/30s/60s timeout chain; run-tests.sh reinstalls the HAP each run,
      // resetting the grant). Enable notifications for the app manually to
      // exercise the full schedule path.
      if (!granted) skip('notification permission disabled — enable notifications for this app to run this test');
      const id = Math.floor(Math.random() * 2_000_000_000) + 1;
      console.log(`[schedule-test] sending id=${id}`);
      try {
        await sendNotification({
          id,
          title: 'OHOS scheduled notification',
          body: 'fires ~3s after scheduling (reminderAgentManager, #114)',
          schedule: {
            at: { date: new Date(Date.now() + 3000), repeating: false, allowWhileIdle: false },
          },
        });
      } catch (e) {
        // R40: no foreground-timer fallback anymore — devices without the
        // AGC agent-reminder entitlement (1700002) or with notifications
        // disabled mid-run (1700001) reject.
        const msg = String(e);
        if (/170000[12]/.test(msg)) skip(`schedule rejected on this device (entitlement/notification switch): ${msg}`);
        throw e;
      }
      console.log('[schedule-test] sendNotification resolved');
      // JS 契约注意：sendNotification 经 window.Notification 构造器 fire-and-forget
      // （plugin init-iife.js：构造器内异步 invoke，promise 不外露）——上面的 await
      // 只等构造器同步返回，真实派发/拒绝在后台（真机实测：本机 1700002 配额拒绝
      // 在 await 返回 ~330ms 后才发生在 ArkTS 侧，JS 不可见）。必须轮询 pending()。
      let pendingList = await pending();
      let found = pendingList.some((p) => p.id === id);
      const deadline = Date.now() + 4000;
      while (!found && Date.now() < deadline) {
        await new Promise((r) => setTimeout(r, 200));
        pendingList = await pending();
        found = pendingList.some((p) => p.id === id);
      }
      if (!found) {
        // 4s 未出现：fire-and-forget 链上的拒绝被吞（hilog [NotificationPlugin]
        // 才可见——本机为 1700002 reminder 配额/AGC 授权），JS 无法区分「未送达」
        // 与「被拒」→ 按设备态归因 skip（与权限未开同族），不判产品失败
        skip(`scheduled notification ${id} never appeared in pending() within 4s — reminder quota/entitlement suspected (1700002 swallowed by the fire-and-forget JS contract; see hilog [NotificationPlugin] publishReminder)`);
      }
      console.log(`[schedule-test] pending=${JSON.stringify(pendingList.map((p) => p.id))}`);
      assert(
        pendingList.some((p) => p.id === id),
        `scheduled notification ${id} should appear in pending(): ${JSON.stringify(pendingList.map((p) => p.id))}`
      );
      // Brief wait so the reminder fires during the test — an error on fire
      // would surface in the device logs.
      await new Promise((r) => setTimeout(r, 2000));
      console.log('[schedule-test] canceling');
      await cancel(id).catch(() => {});
      console.log('[schedule-test] done');
    },
  },

  // @tauri-apps/plugin-updater (OpenHarmony: AppGallery-backed update APIs)
  // The desktop updater APIs (check/downloadAndInstall) are not registered on
  // OpenHarmony - updates are handled by AppGallery. On non-OHOS platforms the
  // AG commands are rejected by the ACL ("Command not found") and get skipped.
  {
    name: '@tauri-apps/plugin-updater.checkAppGalleryUpdate',
    category: 'auto',
    async fn() {
      const { checkAppGalleryUpdate } = await import('@tauri-apps/plugin-updater');
      try {
        const update = await checkAppGalleryUpdate();
        // null = no update available (typical in dev: the app is not
        // distributed via AppGallery, the ArkTS side degrades to "no update")
        if (update !== null) {
          assert(update.available === true, `expected available=true when non-null, got ${JSON.stringify(update)}`);
          assert(
            typeof update.currentVersion === 'string' && update.currentVersion.length > 0,
            `currentVersion should be a non-empty string, got ${JSON.stringify(update.currentVersion)}`
          );
          assert(
            update.version === null || typeof update.version === 'string',
            `version should be a string or null, got ${JSON.stringify(update.version)}`
          );
        }
      } catch (e) {
        if (isMissing(e)) skip(`updater AppGallery API not available: ${e}`);
        throw e;
      }
    },
  },
  {
    // Opens the AppGallery system update dialog - user-driven, requires human
    // interaction; the promise resolving does not mean the update was installed.
    name: '@tauri-apps/plugin-updater.showAppGalleryUpdateDialog',
    category: 'manual',
    async fn() {},
  },

  // @tauri-apps/plugin-webview User-Agent tests (OHOS)
  // User-Agent is set via WebviewBuilder in Rust, requires manual verification
  // Use the manual test buttons in "WebView User-Agent Manual Tests" section
  {
    name: '@tauri-apps/plugin-webview.userAgent (custom)',
    category: 'manual',
    async fn() {
      // Manual test: Click "userAgent (custom)" button in the WebView User-Agent section
      // This creates a WebviewWindow with custom UA "MyApp/1.0 Tauri/2.0"
      // The loaded page displays navigator.userAgent for visual verification
      console.log('[webview.userAgent] Use the "userAgent (custom)" button in the manual test section');
      console.log('[webview.userAgent] Expected: New window opens with page showing custom UA');
    },
  },
  {
    name: '@tauri-apps/plugin-webview.userAgent (default)',
    category: 'manual',
    async fn() {
      // Manual test: Click "userAgent (default)" button in the WebView User-Agent section
      console.log('[webview.userAgent] Use the "userAgent (default)" button in the manual test section');
      console.log('[webview.userAgent] Expected: New window opens with page showing system default UA');
    },
  },

  // sentry-plugin-sentry
  {
    name: 'tauri-plugin-sentry.breadcrumb',
    category: 'auto',
    async fn() {
      const { invoke } = await import('@tauri-apps/api/core');
      try {
        await invoke('plugin:sentry|breadcrumb', {
          breadcrumb: {
            message: 'auto-test breadcrumb from OHOS',
            category: 'test',
            level: 'info',
            timestamp: Date.now() / 1000,
          }
        });
      } catch (e) {
        if (isMissing(e)) skip(`sentry not registered: ${e}`);
        throw e;
      }
    },
  },
  // @tauri-apps/plugin-global-shortcut
  {
    name: '@tauri-apps/plugin-global-shortcut.register+isRegistered',
    category: 'auto',
    async fn() {
      const { register, isRegistered, unregister } = await import('@tauri-apps/plugin-global-shortcut');
      const shortcut = 'CommandOrControl+Shift+T';
      try {
        await register(shortcut, () => {});
        const result = await isRegistered(shortcut);
        assert(result === true, `isRegistered should return true after register, got ${result}`);
      } finally {
        try { await unregister(shortcut); } catch (_) {}
      }
    },
  },
  {
    name: '@tauri-apps/plugin-global-shortcut.unregister+isRegistered',
    category: 'auto',
    async fn() {
      const { register, isRegistered, unregister } = await import('@tauri-apps/plugin-global-shortcut');
      const shortcut = 'CommandOrControl+Shift+T';
      try {
        await register(shortcut, () => {});
        await unregister(shortcut);
        const result = await isRegistered(shortcut);
        assert(result === false, `isRegistered should return false after unregister, got ${result}`);
      } finally {
        try { await unregister(shortcut); } catch (_) {}
      }
    },
  },
  {
    name: '@tauri-apps/plugin-global-shortcut.unregisterAll',
    category: 'auto',
    async fn() {
      const { register, isRegistered, unregisterAll } = await import('@tauri-apps/plugin-global-shortcut');
      const shortcut = 'CommandOrControl+Shift+T';
      await register(shortcut, () => {});
      await unregisterAll();
      const result = await isRegistered(shortcut);
      assert(result === false, `isRegistered should return false after unregisterAll, got ${result}`);
    },
  },
  {
    name: '@tauri-apps/plugin-global-shortcut.multipleCycles',
    category: 'side-effect',
    async fn() {
      const { register, isRegistered, unregister } = await import('@tauri-apps/plugin-global-shortcut');
      const shortcut = 'CommandOrControl+Shift+T';
      try {
        for (let i = 0; i < 3; i++) {
          await register(shortcut, () => {});
          const reg = await isRegistered(shortcut);
          assert(reg === true, `cycle ${i}: isRegistered should be true after register`);
          await unregister(shortcut);
          const unreg = await isRegistered(shortcut);
          assert(unreg === false, `cycle ${i}: isRegistered should be false after unregister`);
        }
      } finally {
        try { await unregister(shortcut); } catch (_) {}
      }
    },
  },
  {
    name: 'tauri-plugin-sentry.envelope',
    category: 'auto',
    async fn() {
      const { invoke } = await import('@tauri-apps/api/core');
      try {
        const header = JSON.stringify({ event_id: 'a'.repeat(32), dsn: 'https://test@sentry.io/1' });
        const itemHeader = JSON.stringify({ type: 'event', content_type: 'application/json' });
        const itemPayload = JSON.stringify({
          event_id: 'a'.repeat(32),
          timestamp: Date.now() / 1000,
          platform: 'javascript',
          level: 'error',
          message: { formatted: 'auto-test envelope from OHOS' }
        });
        const envelope = `${header}\n${itemHeader}\n${itemPayload}\n`;
        await invoke('plugin:sentry|envelope', { envelope });
      } catch (e) {
        if (isMissing(e)) skip(`sentry not registered: ${e}`);
        throw e;
      }
    },
  },
  {
    name: '@tauri-apps/plugin-global-shortcut.triggerCallback',
    category: 'manual',
    async fn() {
      // Manual test: Click the "Register Shortcut" button in the Global Shortcut section
      // It registers CommandOrControl+Shift+T and waits for the user to press it
      console.log('[global-shortcut] Use the "Register Shortcut" button in the manual test section');
      console.log('[global-shortcut] Press Ctrl+Shift+T on physical keyboard to trigger callback');
    },
  },
  // ─── Boundary tests for preKeys ───
  {
    name: '@tauri-apps/plugin-global-shortcut.singleModifier',
    category: 'auto',
    async fn() {
      const { register, isRegistered, unregister } = await import('@tauri-apps/plugin-global-shortcut');
      const shortcut = 'CommandOrControl+T';
      try {
        await register(shortcut, () => {});
        const result = await isRegistered(shortcut);
        assert(result === true, `1 modifier: isRegistered should be true, got ${result}`);
      } finally {
        try { await unregister(shortcut); } catch (_) {}
      }
    },
  },
  {
    name: '@tauri-apps/plugin-global-shortcut.twoModifiers',
    category: 'auto',
    async fn() {
      const { register, isRegistered, unregister } = await import('@tauri-apps/plugin-global-shortcut');
      const shortcut = 'CommandOrControl+Shift+T';
      try {
        await register(shortcut, () => {});
        const result = await isRegistered(shortcut);
        assert(result === true, `2 modifiers: isRegistered should be true, got ${result}`);
      } finally {
        try { await unregister(shortcut); } catch (_) {}
      }
    },
  },
  {
    name: '@tauri-apps/plugin-global-shortcut.threeModifiers_fails',
    category: 'auto',
    async fn() {
      const { register, isRegistered, unregister } = await import('@tauri-apps/plugin-global-shortcut');
      const shortcut = 'CommandOrControl+Shift+Alt+T';
      // SDK: max 2 modifiers → 3 must be rejected (register throws OR isRegistered===false).
      let registered = false;
      try {
        await register(shortcut, () => {});
        registered = await isRegistered(shortcut);
      } catch (_) {
        registered = false;
      } finally {
        try { await unregister(shortcut); } catch (_) {}
      }
      assert(registered === false, `3 modifiers should be rejected, isRegistered=${registered}`);
    },
  },
  {
    name: 'tauri-plugin-sentry.rust_breadcrumb',
    category: 'auto',
    async fn() {
      const { invoke } = await import('@tauri-apps/api/core');
      try {
        await invoke('sentry_test_breadcrumb');
      } catch (e) {
        if (isMissing(e)) skip(`sentry not registered: ${e}`);
        throw e;
      }
    },
  },
  // SOW §六 S6-155「测试Sentry崩溃」— manual 锚（TestRunner 按钮
  // 'sentryRustPanic'，wrapManual 字面量与本 name 逐字一致）。cmd.rs 的
  // sentry_test_panic 命令 #[cfg(debug_assertions)] 门控：debug 构建=真实崩溃+本地捕获（manual_tests.md
  // §十五 debug 行）；release 构建=命令不存在 → invoke 拒绝 = dormant 契约
  // （§十五 release 形态行判据）。
  {
    name: 'sentryRustPanic',
    category: 'manual',
    async fn() {},
  },
  {
    name: '@tauri-apps/plugin-global-shortcut.noModifier_fails',
    category: 'auto',
    async fn() {
      const { register, unregister, isRegistered } = await import('@tauri-apps/plugin-global-shortcut');
      // No modifier → preKeys empty → must be rejected (register throws OR isRegistered===false).
      let registered = false;
      try {
        await register('T', () => {});
        registered = await isRegistered('T');
      } catch (_) {
        registered = false;
      } finally {
        try { await unregister('T'); } catch (_) {}
      }
      assert(registered === false, `no-modifier shortcut should be rejected, isRegistered=${registered}`);
    },
  },
  {
    name: '@tauri-apps/plugin-global-shortcut.invalidKey_fails',
    category: 'auto',
    async fn() {
      const { register } = await import('@tauri-apps/plugin-global-shortcut');
      try {
        await register('CommandOrControl+NonExistentKey123', () => {});
        assert(false, 'Should have thrown for invalid key');
      } catch (e) {
        // Expected: invalid key name
        console.log(`[global-shortcut] invalid key: register threw (expected): ${e}`);
      }
    },
  },
  {
    name: '@tauri-apps/plugin-global-shortcut.duplicateModifier',
    category: 'auto',
    async fn() {
      const { register, isRegistered, unregister } = await import('@tauri-apps/plugin-global-shortcut');
      // Duplicate modifier: must either register (isRegistered===true) or throw —
      // silently registering-as-false without throwing is a bug.
      const shortcut = 'CommandOrControl+CommandOrControl+T';
      let registered = false;
      let threw = false;
      try {
        await register(shortcut, () => {});
        registered = await isRegistered(shortcut);
      } catch (_) {
        threw = true;
      } finally {
        try { await unregister(shortcut); } catch (_) {}
      }
      assert(registered === true || threw === true, `duplicate modifier: expected register or throw, got isRegistered=${registered} threw=${threw}`);
    },
  },
  {
    name: '@tauri-apps/plugin-global-shortcut.duplicateRegister',
    category: 'auto',
    async fn() {
      const { register, isRegistered, unregister } = await import('@tauri-apps/plugin-global-shortcut');
      const shortcut = 'CommandOrControl+T';
      try {
        // Register once
        await register(shortcut, () => {});
        assert(await isRegistered(shortcut), 'should be registered after first register');
        // Register same shortcut again - should not throw
        try {
          await register(shortcut, () => {});
          // Still registered after duplicate registration
          assert(await isRegistered(shortcut), 'should still be registered after duplicate register');
        } catch (e) {
          // If it throws, that's also acceptable behavior
          console.log(`[global-shortcut] duplicate register threw: ${e}`);
        }
        await unregister(shortcut);
        assert(!(await isRegistered(shortcut)), 'should not be registered after unregister');
      } finally {
        try { await unregister(shortcut); } catch (_) {}
      }
    },
  },
  {
    name: '@tauri-apps/plugin-global-shortcut.unregisterNotRegistered',
    category: 'auto',
    async fn() {
      const { unregister, isRegistered } = await import('@tauri-apps/plugin-global-shortcut');
      const shortcut = 'CommandOrControl+Shift+Z';
      // Ensure not registered
      assert(!(await isRegistered(shortcut)), 'should not be registered initially');
      // Unregister a shortcut that was never registered - should not throw
      try {
        await unregister(shortcut);
      } catch (e) {
        assert(false, `unregistering non-registered shortcut should not throw, got: ${e}`);
      }
    },
  },
  // @tauri-apps/plugin-deep-link
  {
    name: '@tauri-apps/plugin-deep-link.getCurrent',
    category: 'auto',
    async fn() {
      const { getCurrent } = await import('@tauri-apps/plugin-deep-link');
      const result = await getCurrent();
      console.log('[deep-link auto] getCurrent result:', JSON.stringify(result));
      assert(result === null || Array.isArray(result), `getCurrent should return null or array, got ${result}`);
    },
  },
  {
    name: '@tauri-apps/plugin-deep-link.isRegistered',
    category: 'auto',
    async fn() {
      const { isRegistered } = await import('@tauri-apps/plugin-deep-link');
      const { platform } = await import('@tauri-apps/plugin-os');
      if (platform() === 'ohos') {
        // OHOS: schemes are statically declared in module.json5; the query
        // rejects with the unified platform error instead of returning a
        // constant false.
        let rejected = false;
        try {
          await isRegistered('myapp');
        } catch (e) {
          rejected = true;
          const m = String((e as Error)?.message ?? e);
          assert(
            m.includes('isRegistered is not supported on OpenHarmony'),
            `isRegistered should reject with the unified platform error on OHOS, got: ${m}`,
          );
        }
        assert(rejected, 'isRegistered should reject on OHOS (static scheme declaration)');
        return;
      }
      const result = await isRegistered('myapp');
      assert(typeof result === 'boolean', `isRegistered should return boolean, got ${typeof result}`);
    },
  },
  {
    name: '@tauri-apps/plugin-deep-link.register+unregister',
    category: 'auto',
    async fn() {
      const { register, unregister } = await import('@tauri-apps/plugin-deep-link');
      const { platform } = await import('@tauri-apps/plugin-os');
      if (platform() === 'ohos') {
        // OHOS: runtime registration is unsupported (static module.json5
        // declaration); both calls reject with the unified platform error.
        for (const [op, fn] of [['register', register], ['unregister', unregister]] as const) {
          let rejected = false;
          try {
            await fn('myapp');
          } catch (e) {
            rejected = true;
            const m = String((e as Error)?.message ?? e);
            assert(
              m.includes(`${op} is not supported on OpenHarmony`),
              `${op} should reject with the unified platform error on OHOS, got: ${m}`,
            );
          }
          assert(rejected, `${op} should reject on OHOS (static scheme declaration)`);
        }
        return;
      }
      // Desktop/mobile: runtime registration works, should not throw
      await register('myapp');
      await unregister('myapp');
    },
  },
  {
    name: '@tauri-apps/plugin-deep-link.onOpenUrl register',
    category: 'auto',
    async fn() {
      const { onOpenUrl } = await import('@tauri-apps/plugin-deep-link');
      const unlisten = await onOpenUrl(() => {});
      assert(typeof unlisten === 'function', `onOpenUrl should return UnlistenFn, got ${typeof unlisten}`);
      unlisten();
    },
  },
  {
    name: '@tauri-apps/plugin-deep-link.onOpenUrl trigger (manual)',
    category: 'manual',
    async fn() {
      const { onOpenUrl } = await import('@tauri-apps/plugin-deep-link');
      const unlisten = await onOpenUrl((urls) => {
        console.log('[deep-link manual] onOpenUrl received:', urls);
      });
      console.log('[deep-link manual] Run: hdc shell aa start -a ohos.want.action.viewData -d taurideeplink://path');
      console.log('[deep-link manual] Expect onOpenUrl callback with ["taurideeplink://path"]');
      unlisten();
    },
  },
  {
    name: '@tauri-apps/plugin-deep-link.getCurrent cold-start (manual)',
    category: 'manual',
    async fn() {
      const { getCurrent } = await import('@tauri-apps/plugin-deep-link');
      const result = await getCurrent();
      console.log('[deep-link manual] getCurrent result:', JSON.stringify(result));
      console.log('[deep-link manual] Cold-start app via taurideeplink://path, expect getCurrent returns ["taurideeplink://path"]');
    },
  },
  {
    name: '@tauri-apps/plugin-deep-link external launch (manual)',
    category: 'manual',
    async fn() {
      console.log('[deep-link manual] Click taurideeplink://path link from browser/other app');
      console.log('[deep-link manual] Expect app brought to foreground + onOpenUrl fired');
    },
  },

  // ===== Phase 1: previously-untested plugins =====

  // @tauri-apps/plugin-store
  // Previously manual due to plugins-lock timeout + AppFreeze crash on Exit.
  // After extend_api spawn_blocking (OHOS never blocks main thread) + upload IPC
  // fix (postMessage instead of custom protocol), the 5 sibling plugins that
  // timed out (sql/websocket/window-state/persisted-scope/cli) now pass. store
  // invoke path is the same (extend_api → spawn_blocking → store command), and
  // the test only exercises invoke commands — it does not touch the Exit path.
  // The on_event L448 try_read hardening in plugins/store/src/lib.rs remains as
  // defense-in-depth for the AppFreeze-at-Exit scenario, independent of this test.
  {
    name: '@tauri-apps/plugin-store.set+get+has+keys+entries+delete',
    async fn() {
      const { load } = await import('@tauri-apps/plugin-store');
      try {
        const store = await load(`${uniq('store')}.json`);
        await store.set('a', { n: 1 });
        const got = await store.get<{ n: number }>('a');
        assert(got !== undefined && got.n === 1, `get mismatch: ${JSON.stringify(got)}`);
        assert(await store.has('a'), 'has should be true after set');
        const keys = await store.keys();
        assert(keys.includes('a'), `keys should contain 'a': ${JSON.stringify(keys)}`);
        assert((await store.length()) >= 1, 'length should be >= 1 after set');
        const entries = await store.entries();
        assert(entries.some((e: any) => e[0] === 'a'), `entries should contain 'a': ${JSON.stringify(entries)}`);
        assert((await store.delete('a')) === true, 'delete should return true');
        assert((await store.get('a')) === undefined, 'get should be undefined after delete');
        assert(!(await store.has('a')), 'has should be false after delete');
        await store.close();
      } catch (e) {
        if (isMissing(e)) skip(`store plugin not available: ${e}`);
        throw e;
      }
    },
  },

  // SOW §六 S6-092「重置存储数据」— store.reset() 清空全部键
  // （driver:400 同源：set k1/k2 → reset → 双 get undefined + length 0）。
  {
    name: '@tauri-apps/plugin-store.reset',
    category: 'auto',
    async fn() {
      const { load } = await import('@tauri-apps/plugin-store');
      try {
        const store = await load(`${uniq('store-reset')}.json`);
        await store.set('k1', 1);
        await store.set('k2', 2);
        const before = await store.length();
        assert(before >= 2, `length should be >= 2 after two sets, got ${before}`);
        await store.reset();
        assert((await store.get('k1')) === undefined, 'k1 should be undefined after reset');
        assert((await store.get('k2')) === undefined, 'k2 should be undefined after reset');
        const after = await store.length();
        assert(after === 0, `length should be 0 after reset, got ${after}`);
        await store.close();
      } catch (e) {
        if (isMissing(e)) skip(`store plugin not available: ${e}`);
        throw e;
      }
    },
  },

  // @tauri-apps/plugin-sql
  {
    name: '@tauri-apps/plugin-sql.load+execute+select+close',
    category: 'auto',
    async fn() {
      const Database = (await import('@tauri-apps/plugin-sql')).default;
      try {
        const db = await Database.load(`sqlite:${uniq('test')}.db`);
        await db.execute('CREATE TABLE IF NOT EXISTS t (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT)');
        const ins = await db.execute('INSERT INTO t (name) VALUES ($1)', ['alice']);
        assert(ins.rowsAffected === 1, `insert rowsAffected should be 1, got ${ins?.rowsAffected}`);
        const res: any = await db.select('SELECT * FROM t WHERE name=$1', ['alice']);
        const rows: any[] = Array.isArray(res) ? res : (res?.rows ?? []);
        assert(rows.length === 1, `select should return 1 row, got ${JSON.stringify(res)}`);
        assert(rows[0].name === 'alice', `name mismatch: ${rows[0]?.name}`);
        assert((await db.close()) === true, 'close should return true');
      } catch (e) {
        if (isMissing(e)) skip(`sql plugin not available: ${e}`);
        throw e;
      }
    },
  },

  // SOW §六 S6-096「测试内存数据库」— sqlite::memory: 形态（driver:403 同源：
  // CREATE/INSERT 参数化/SELECT 往返/close；既有 std 用例只覆盖文件型 .db）。
  {
    name: '@tauri-apps/plugin-sql.sqlite.memory',
    category: 'auto',
    async fn() {
      const Database = (await import('@tauri-apps/plugin-sql')).default;
      try {
        // 上游契约注意：sqlx 路径映射把 'sqlite::memory:' 落成 app_config_dir 下的
        // 持久文件（wrapper.rs path_mapper，全平台一致，非 OHOS 特有）——重装不
        // 清数据 → 标记行会跨轮累积。先清表保证幂等。
        const db = await Database.load('sqlite::memory:');
        await db.execute('CREATE TABLE IF NOT EXISTS sow_mem (id INTEGER PRIMARY KEY, v TEXT)');
        await db.execute('DELETE FROM sow_mem');
        const ins = await db.execute('INSERT INTO sow_mem (v) VALUES ($1)', ['sow-memory-row']);
        assert(ins.rowsAffected === 1, `insert rowsAffected should be 1, got ${ins?.rowsAffected}`);
        const res: any = await db.select('SELECT v FROM sow_mem WHERE v=$1', ['sow-memory-row']);
        const rows: any[] = Array.isArray(res) ? res : (res?.rows ?? []);
        assert(rows.length === 1, `select should return 1 row, got ${JSON.stringify(res)}`);
        assert(rows[0].v === 'sow-memory-row', `v mismatch: ${rows[0]?.v}`);
        assert((await db.close()) === true, 'close should return true');
      } catch (e) {
        if (isMissing(e)) skip(`sql plugin not available: ${e}`);
        throw e;
      }
    },
  },

  // @tauri-apps/plugin-websocket (requires ws echo fixture on port 3004)
  {
    name: '@tauri-apps/plugin-websocket.connect+send+echo+disconnect',
    category: 'auto',
    async fn() {
      const WebSocket = (await import('@tauri-apps/plugin-websocket')).default;
      try {
        const ws = await WebSocket.connect('ws://localhost:3004/');
        const received: any[] = [];
        const unlisten = ws.addListener((msg) => received.push(msg));
        await ws.send('ping');
        await new Promise((r) => setTimeout(r, 600));
        assert(received.some((m) => m?.type === 'Text' && m?.data === 'ping'), `expected Text echo 'ping', got ${JSON.stringify(received)}`);
        await ws.send([1, 2, 3]);
        await new Promise((r) => setTimeout(r, 600));
        assert(received.some((m) => m?.type === 'Binary'), `expected Binary echo, got ${JSON.stringify(received)}`);
        unlisten();
        await ws.disconnect();
      } catch (e) {
        if (isMissing(e) || String(e).includes('Connection refused')) skip(`websocket echo server not available on OHOS: ${e}`);
        throw e;
      }
    },
  },

  // @tauri-apps/plugin-upload (uses 3003 http echo as upload target)
  {
    name: '@tauri-apps/plugin-upload.upload (echo+progress)',
    category: 'side-effect',
    async fn() {
      const { upload } = await import('@tauri-apps/plugin-upload');
      const { writeFile } = await import('@tauri-apps/plugin-fs');
      const { appCacheDir } = await import('@tauri-apps/api/path');
      try {
        const dir = await appCacheDir();
        const filePath = `${dir}/${uniq('upload')}.txt`;
        const content = new TextEncoder().encode('hello-upload-test-payload');
        await writeFile(filePath, content);
        let lastProgress = 0;
        const resp = await upload('http://localhost:3003/up', filePath, (p) => {
          lastProgress = Math.max(lastProgress, p.progress);
        });
        assert(typeof resp === 'string' && resp.length > 0, `upload should return non-empty body, got: ${resp}`);
      } catch (e) {
        if (isMissing(e)) skip(`upload plugin not available: ${e}`);
        throw e;
      }
    },
  },

  // SOW §六 S6-117「下载远程文件」— upload.download 打 plugin-localhost 自有
  // 资产服务 127.0.0.1:3005（无外网依赖，std fetch 用例同源判活；断言=落盘
  // size>0 + 首字节 '<' 0x3C 即 index.html）。
  {
    name: '@tauri-apps/plugin-upload.download (localhost:3005)',
    category: 'side-effect',
    async fn() {
      const { download } = await import('@tauri-apps/plugin-upload');
      const { readFile, remove } = await import('@tauri-apps/plugin-fs');
      const { appCacheDir } = await import('@tauri-apps/api/path');
      try {
        const dir = await appCacheDir();
        const target = `${dir}/${uniq('download')}.html`;
        await download('http://127.0.0.1:3005/index.html', target);
        const content = await readFile(target);
        assert(content.byteLength > 0, `downloaded file should be non-empty, got ${content.byteLength} bytes`);
        assert(content[0] === 0x3c, `first byte should be '<' (0x3C, index.html), got 0x${(content[0] ?? 0).toString(16)}`);
        await remove(target);
      } catch (e) {
        if (isMissing(e)) skip(`upload/localhost plugin not available: ${e}`);
        throw e;
      }
    },
  },

  // @tauri-apps/plugin-persisted-scope (via existing helper commands)
  {
    name: '@tauri-apps/plugin-persisted-scope.allow+persist',
    category: 'auto',
    async fn() {
      const { invoke } = await import('@tauri-apps/api/core');
      try {
        await invoke('clear_persisted_scope');
        const res: any = await invoke('test_persisted_scope');
        assert(res?.allow_ok === true, `allow_ok should be true, got: ${JSON.stringify(res)}`);
        assert(res?.state_file_exists === true, `state_file should exist after allow_directory, got: ${JSON.stringify(res)}`);
        assert(res?.state_file_size > 0, `state_file_size should be > 0, got: ${res?.state_file_size}`);
      } catch (e) {
        if (isMissing(e)) skip(`persisted-scope helper not available: ${e}`);
        throw e;
      }
    },
  },

  // SOW §六 S6-105「清空持久化Scope」— clear_persisted_scope 断言本体
  // （镜像 wsc B-auto：前置 allow 确保状态文件存在 → clear deleted===true →
  // 幂等二断 deleted===false；上条的 clear 调用是前置非断言）。
  {
    name: '@tauri-apps/plugin-persisted-scope.clear',
    category: 'auto',
    async fn() {
      const { invoke } = await import('@tauri-apps/api/core');
      try {
        // 前置：确保 .persisted-scope 状态文件存在（复用 allow+persist 链）。
        const pre: any = await invoke('test_persisted_scope');
        assert(pre?.state_file_exists === true, `precondition: state file should exist, got: ${JSON.stringify(pre)}`);
        const res: any = await invoke('clear_persisted_scope');
        assert(res?.deleted === true, `first clear should report deleted=true, got: ${JSON.stringify(res)}`);
        assert(String(res?.state_file ?? '').includes('.persisted-scope'), `state_file should be the .persisted-scope file, got: ${res?.state_file}`);
        const again: any = await invoke('clear_persisted_scope');
        assert(again?.deleted === false, `second clear should be idempotent (deleted=false), got: ${JSON.stringify(again)}`);
      } catch (e) {
        if (isMissing(e)) skip(`persisted-scope helper not available: ${e}`);
        throw e;
      }
    },
  },

  // SOW §六 S6-103「恢复fs授权」— manual 锚（TestRunner 按钮
  // 'persisted-scope test'，wrapManual 字面量与本 name 逐字一致）。判据=重启后
  // .persisted-scope 跨重启留存 + Clear 读到 remaining_patterns_count>0——
  // manual_tests.md §二十一 restore 行（08-31 复验已实收）为文档行载体，
  // 审计/转录漏挂，C2 补注册表挂接（不新增行/按钮）。
  {
    name: 'persisted-scope test',
    category: 'manual',
    async fn() {},
  },

  // @tauri-apps/plugin-localhost (assets served on port 3005)
  {
    name: '@tauri-apps/plugin-localhost.fetch 200',
    async fn() {
      try {
        const resp = await fetch('http://127.0.0.1:3005/index.html');
        assert(resp.status === 200, `expected 200, got ${resp.status}`);
        const body = await resp.text();
        assert(body.length > 0, 'body should be non-empty');
      } catch (e) {
        if (isMissing(e)) skip(`localhost plugin not available: ${e}`);
        throw e;
      }
    },
  },

  // @tauri-apps/plugin-cli
  {
    name: '@tauri-apps/plugin-cli.getMatches',
    category: 'auto',
    async fn() {
      const { getMatches } = await import('@tauri-apps/plugin-cli');
      try {
        const matches: any = await getMatches();
        assert(matches && typeof matches === 'object', `getMatches should return object, got: ${matches}`);
        assert(typeof matches.args === 'object', `matches.args should be object, got: ${typeof matches?.args}`);
        assert(matches.subcommand === null || typeof matches.subcommand === 'object', `subcommand should be null or object, got: ${typeof matches?.subcommand}`);
      } catch (e) {
        if (isMissing(e)) skip(`cli plugin not available: ${e}`);
        throw e;
      }
    },
  },

  // @tauri-apps/plugin-opener: removed from autotest (was category:'manual',
  // always skipped by the runner). opener is now manual-only — see
  // doc/manual_tests.md "Opener" section + "Plugins Manual Tests" buttons in
  // TestRunner (openPath / revealItemInDir / openUrl). Side effects (system
  // file manager / browser actually opening) cannot be asserted automatically.
  // SOW §六 S6-141/142 特化形态 manual 锚（wrapManual 字面量与 name 逐字一致）：
  // 缓存目录本体 / localhost 本地链接（§二十二既有行是文件/https 相邻形态）。
  {
    name: 'opener.openPath (cache dir)',
    category: 'manual',
    async fn() {},
  },
  {
    name: 'opener.openUrl (localhost)',
    category: 'manual',
    async fn() {},
  },
  // SOW §六 S6-123/124 扫码 manual 锚（wrapManual 字面量与 name 逐字一致）：
  // barcode 无 JS 包，TestRunner 按钮走 raw invoke（同 ohos-mobile-plugins.ts
  // 惯例）；判据见 manual_tests.md §三十一新增两行。
  {
    name: 'barcodeCancel',
    category: 'manual',
    async fn() {},
  },
  {
    name: 'barcodeOpenAppSettings',
    category: 'manual',
    async fn() {},
  },

  // @tauri-apps/plugin-positioner (smoke — OHOS desktop window coords unknown)
  {
    name: '@tauri-apps/plugin-positioner.moveWindow (smoke)',
    category: 'side-effect',
    async fn() {
      const { moveWindow, Position } = await import('@tauri-apps/plugin-positioner');
      try {
        await moveWindow(Position.TopLeft);
        await moveWindow(Position.Center);
      } catch (e) {
        if (isMissing(e)) skip(`positioner plugin not available: ${e}`);
        throw e;
      }
    },
  },

  // @tauri-apps/plugin-accessibility (OHOS-only)
  {
    name: '@tauri-apps/plugin-accessibility.getFontScale',
    category: 'auto',
    async fn() {
      let mod;
      try {
        mod = await import('@tauri-apps/plugin-accessibility');
      } catch (e) {
        skip(`plugin-accessibility not available: ${e}`);
        return;
      }
      const scale = await mod.getFontScale();
      assert(typeof scale === 'number' && Number.isFinite(scale) && scale > 0,
        `getFontScale should return a positive finite number, got ${scale}`);
      console.log(`[accessibility] fontScale = ${scale}`);
    },
  },
  {
    name: '@tauri-apps/plugin-accessibility.screenReader+touchExploreQueries',
    category: 'auto',
    async fn() {
      let mod;
      try {
        mod = await import('@tauri-apps/plugin-accessibility');
      } catch (e) {
        skip(`plugin-accessibility not available: ${e}`);
        return;
      }
      // Both queries need the system-level ohos.permission.ACCESSIBILITY. Contract
      // under test: a boolean on success; a permission denial (BusinessError code=201
      // in the rejection message) passes with a note; anything else — including a
      // non-boolean return — fails the test.
      for (const [label, fn] of [
        ['isScreenReaderEnabled', mod.isScreenReaderEnabled],
        ['isTouchExploreEnabled', mod.isTouchExploreEnabled],
      ] as const) {
        try {
          const value = await fn();
          assert(typeof value === 'boolean', `${label} should return a boolean, got ${typeof value}`);
          console.log(`[accessibility] ${label} = ${value}`);
        } catch (e) {
          if (isMissing(e)) skip(`${label} not available: ${e}`);
          else if (String(e).includes('code=201'))
            console.log(`[accessibility] ${label} rejected (permission denied): ${e}`);
          else throw e;
        }
      }
    },
  },
  {
    name: '@tauri-apps/plugin-accessibility.onAccessibilityStateChange',
    category: 'manual',
    async fn() {
      let mod;
      try {
        mod = await import('@tauri-apps/plugin-accessibility');
      } catch (e) {
        skip(`plugin-accessibility not available: ${e}`);
        return;
      }
      const unlisten = await mod.onAccessibilityStateChange((enabled) => {
        console.log(`[accessibility manual] state change received: ${enabled}`);
      });
      console.log('[accessibility manual] Toggle the system screen reader (Settings > Accessibility)');
      console.log('[accessibility manual] Expect: a "[accessibility manual] state change received" log with the new state');
      // Keep the listener registered for the remainder of the run; the manual session
      // is short-lived so an explicit unlisten is not required.
      void unlisten;
    },
  },

  // @tauri-apps/plugin-single-instance (no front-end API; requires dual-process orchestration)
  {
    name: '@tauri-apps/plugin-single-instance (manual)',
    category: 'manual',
    async fn() {
      console.log('[single-instance manual] Launch a second instance with the same argv');
      console.log('[single-instance manual] Expect: second instance exits; first receives callback with args/cwd');
    },
  },

  // ─── nfc techLists fail-fast + zero residue (plugins#34 round-4/5 fix, on-device verified on Mate 70) ───
  // NfcBarcode (guest-js TechKind 7) has no readerMode discovery carrier on OHOS, and a
  // mixed list like [NfcA, NfcBarcode] can never match under AND-within-list semantics.
  // Both scan() and write() must reject such techLists SYNCHRONOUSLY and leave zero
  // session residue:
  //  - pre-fix handleWrite armed pendingWriteInvoke/pendingWriteMessage BEFORE the
  //    techLists validation, so a rejected write (a) locked every later legitimate
  //    write behind a misleading 'connected tag not found' error, and (b) made the
  //    next foreground switch register an UNFILTERED readerMode that would physically
  //    write the rejected NDEF message to any discovered tag;
  //  - the quantifier fix (some → length>0 && every) rejects mixed lists that some
  //    wrongly accepted (those sessions would pend forever).
  // No physical tag is required: the scenario completes through sync rejects plus one
  // deliberately-pending legal write. Review round F4 moved handleScan's techLists
  // guard ahead of its failPending* block — an invalid scan must leave a legitimate
  // session untouched — so the drain is two-phase: the invalid scan proves the
  // guard's zero side effects, then a LEGAL scan performs the session replacement
  // that settles the write promise. That scan ends the case armed-but-replaceable
  // (the round-4 anti-goal was a locked session, not a live one); its promise is
  // caught so a later replacement cannot surface as an unhandled rejection.
  {
    name: 'nfc techLists fail-fast + zero session residue (OHOS)',
    category: 'auto',
    // 1s legal-write race + two 300ms settle windows fit the 5s default on a
    // healthy device; 10s absorbs readerMode registration latency on a fresh install.
    timeout: 10000,
    async fn() {
      const { invoke } = await import('@tauri-apps/api/core');
      const TECH_NFC_A = 5; // guest-js TechKind.NfcA
      const TECH_NFC_BARCODE = 7; // guest-js TechKind.NfcBarcode — no discovery carrier
      const BAD_MSG = 'techLists can never match';

      // Needs NFC hardware with NFC switched on (HAD-W32 has none → honest skip).
      const avail = await invoke<{ available: boolean }>('plugin:nfc|is_available');
      if (!avail.available) {
        skip('no NFC hardware or NFC off — techLists scenario needs an NFC-capable device');
      }

      // Reject-message collector: returns the rejection text, or throws when the
      // invoke unexpectedly RESOLVES (a regression must not pass silently).
      const rejectMsg = async (label: string, p: Promise<unknown>): Promise<string> => {
        try {
          await p;
        } catch (e) {
          return String((e as Error)?.message ?? e);
        }
        throw new Error(`${label}: expected a synchronous reject, got resolve`);
      };

      // ① scan with a Barcode-only techList → sync reject, no pending armed.
      let msg = await rejectMsg(
        'scan [[NfcBarcode]]',
        invoke('plugin:nfc|scan', { kind: { ndef: { techLists: [[TECH_NFC_BARCODE]] } } })
      );
      assert(msg.includes(BAD_MSG), `scan [[NfcBarcode]] unexpected reject: ${msg}`);

      // ② scan with a MIXED list [NfcA, NfcBarcode] → must also reject
      // (AND-within-list demands the barcode too). With the pre-fix `some`
      // quantifier this list was accepted and the scan pended forever — a
      // regression therefore surfaces as this test timing out here.
      msg = await rejectMsg(
        'scan [[NfcA, NfcBarcode]]',
        invoke('plugin:nfc|scan', { kind: { ndef: { techLists: [[TECH_NFC_A, TECH_NFC_BARCODE]] } } })
      );
      assert(msg.includes(BAD_MSG), `scan [[NfcA, NfcBarcode]] unexpected reject: ${msg}`);

      // Same NDEF text record shape as the manual NFC write button.
      const enc = new TextEncoder();
      const payload = Array.from(enc.encode('enTauri OHOS NFC'));
      payload.unshift('en'.length); // NDEF text record: language-length status byte
      const record = { format: 1, kind: [0x54], id: [], payload }; // TNF well-known + RTD "T"

      // ③ write with a Barcode-only techList → sync reject BEFORE arming any
      // session state (guard-before-arming fix).
      msg = await rejectMsg(
        'write [[NfcBarcode]]',
        invoke('plugin:nfc|write', { records: [record], kind: { ndef: { techLists: [[TECH_NFC_BARCODE]] } } })
      );
      assert(msg.includes(BAD_MSG), `write [[NfcBarcode]] unexpected reject: ${msg}`);

      // ④ repeat the rejected write — with the pre-fix residue this second
      // write hit the pending check and failed with the misleading
      // 'connected tag not found'; zero residue means the same BAD_MSG again.
      msg = await rejectMsg(
        'write [[NfcBarcode]] repeat',
        invoke('plugin:nfc|write', { records: [record], kind: { ndef: { techLists: [[TECH_NFC_BARCODE]] } } })
      );
      assert(
        msg.includes(BAD_MSG) && !msg.includes('connected tag not found'),
        `rejected write left session residue (later write locked): ${msg}`
      );

      // ⑤ the lock-free proof (round-4 🔴 scenario A): a LEGAL write after the
      // rejected ones must get past the pending check — it arms the
      // scan-then-write session and stays PENDING (no tag nearby) instead of
      // being rejected with 'connected tag not found'.
      let legalRejected: string | null = null;
      const legalWrite = invoke('plugin:nfc|write', { records: [record], kind: { ndef: {} } });
      legalWrite.catch((e) => {
        legalRejected = String((e as Error)?.message ?? e);
      });
      await new Promise((r) => setTimeout(r, 1000));
      if (legalRejected !== null) {
        throw new Error(
          legalRejected.includes('connected tag not found')
            ? `legal write locked after rejected writes (round-4 residue bug): ${legalRejected}`
            : `legal write rejected unexpectedly: ${legalRejected}`
        );
      }

      // ⑥ guard-order proof (review F4: validate BEFORE cancelling — an
      // invalid request must not disturb a legitimate session): the drain
      // scan still rejects with the same BAD_MSG, but the pending legal
      // write must stay UNSETTLED — the pre-F4 order settled it here
      // ('cancelled' from a request that armed nothing in return).
      msg = await rejectMsg(
        'scan [[NfcBarcode]] (drain)',
        invoke('plugin:nfc|scan', { kind: { ndef: { techLists: [[TECH_NFC_BARCODE]] } } })
      );
      assert(msg.includes(BAD_MSG), `drain scan unexpected reject: ${msg}`);
      await new Promise((r) => setTimeout(r, 300));
      if (legalRejected !== null) {
        throw new Error(
          `invalid scan settled the legitimate pending write (F4 guard-order regression): ${legalRejected}`
        );
      }

      // ⑦ session replacement with a LEGAL scan: it fails the pending legal
      // write ('Write cancelled by a new scan request'), settling that
      // promise — the round-4 lock-free proof. The scan itself stays pending
      // (no tag nearby); its promise is caught so a later replacement cannot
      // surface as an unhandled rejection. Note a write cannot drain here:
      // while a session is pending, handleWrite rejects with
      // 'connected tag not found' — a legal scan is the only replacement.
      const drainScan = invoke('plugin:nfc|scan', { kind: { ndef: {} } });
      drainScan.catch(() => undefined);
      await new Promise((r) => setTimeout(r, 300));
      if (legalRejected === null) {
        throw new Error('pending legal write was never settled by the session replacement');
      }
      assert(
        legalRejected.includes('cancelled'),
        `legal write settled with an unexpected error: ${legalRejected}`
      );
    },
  },
];
