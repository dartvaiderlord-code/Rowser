# Rowser 0.24.0

Самостоятельный экспериментальный движок на Rust, без WebView/Chromium/Servo/V8.
- CSS: вложенные декорированные блоки с фоном, рамкой, радиусом, padding, ограниченными width/max-width/height и процентной шириной; горизонтальные отступы; простые равные ячейки grid/flex для одноэлементных детей. Это приближённая компоновка, не полный CSS box model.
- SVG: path M/L/H/V/C/Q/Z (один подконтур, относительные и абсолютные команды, ограниченное число точек); translate/scale/rotate(angle)/matrix, в том числе в группах. Нет дуг, сложных составных путей, градиентов, текстов. Без внешних ссылок.
- JavaScript: Math (базовые функции), String/Number/Boolean, getAttribute; сохраняются прежние лимиты и opt-in JS.
- Интерфейс: рисованные иконки навигации, светлая или тёмная панель (страницы светлые), общие закладки, удаление закладок, сохранение закладок и темы в локальном JSON. Android private app data directory; на ПК пользовательский каталог конфигурации. Не сохраняются cookies, история или пароли.
- JS Lab 4 проверяет CSS-контейнер, простые grid-ячейки и SVG-кривую вместе с предыдущими тестами.

Google всё ещё может требовать полноценного JS/DOM. HTML-поиск DuckDuckGo сохранён. Не использовать для конфиденциальных данных. Кеширование и полноценные Flexbox/Grid, Promise/Fetch, SVG gradients пока отсутствуют.
APK: Actions → Build Android APK → Artifacts → rowser-0.24-android-arm64.

## 0.9 — compatibility
- HTML: optional end tags for common elements, generic bounded attributes, stricter raw-text end tags.
- CSS: attribute selectors, adjacent/general siblings, selected structural pseudo-classes, simple width media queries and !important cascade. Viewport-aware reflow; images hidden at initial load may need reload after resize. CSS remains a subset.
- JS: shared selector matcher, document readyState/documentElement, named or anonymous function callbacks (no closures), simplified DOMContentLoaded called immediately after parsing, basic string methods and array join, attribute changes, multiple declarations. Existing limits remain. No full ECMAScript, Promise or Fetch API.
- GET forms: single select, checkbox, multiline textarea; no password/file submission. Standard Android keyboard remains.
- JS Lab 5 tests CSS media and new syntax. Google compatibility is not guaranteed. No embedded ready-made browser/JS engine. All newly written application modules are Rust.

## 0.10 — compatibility and regression tests
- Native JS: short-circuit &&, ||, ??; conditional operator; undefined and basic typeof; primitive equality/coercion improvements and compound assignments. No general expression assignments, closures or full ECMA compatibility. Mixing ?? with &&/|| without parentheses is not validated; this is still a subset.
- CSS: bounded inherited custom properties and var() with fallbacks, basic whitespace preservation. aria-hidden no longer hides visible content. Detached styles are ignored. CSS variables support simple values, not the complete CSS grammar.
- Lab 6 and regression tests. Engine tests run before SDK installation. Android keyboard unchanged. Google Search remains unverified. No third-party browser/JS engine added.

## 0.11 preview
Native bounded JSON parser/serializer (no new dependency), Array.isArray, slice/includes/indexOf (single argument for lookup), Object.keys/values/entries (sorted object keys; not ECMAScript insertion ordering), deferred DOMContentLoaded after initial scripts. JSON supports Unicode scalar values and paired surrogate escapes; lone surrogate escapes rejected. JSON revivers/replacers and mutable object aliasing not implemented. The actual embedded lab is tested in CI. Still no Promise/Fetch and no guaranteed Google compatibility. Preview branch is separate from stable main.

## 0.12 preview
- Bounded nested DOM subtree insertion and moves, remove/removeChild, children/childElementCount/firstElementChild/lastElementChild/isConnected, matches/contains. Queries traverse current document order. Cycles and excessive subtree depth/size rejected before detaching nodes.
- JS break/continue in braced while/for loops; no labels. queueMicrotask with named or anonymous callbacks, FIFO at script checkpoint, shared execution budget and transactional rollback; max 32 callbacks per checkpoint. This is a simplified event loop, not full Promise or async/await semantics. No new dependencies or network APIs.
- Regression tests for loop flow, microtask order/rollback, DOM moves/cycle rejection and actual Lab 8. Existing Android UI and keyboard retained. Google compatibility remains unverified.

## 0.13 preview
Native experimental Promise records with resolve/reject, then/catch, FIFO microtask reactions, value forwarding and adoption of native promises. Named and function-expression callbacks, no closures or arrow functions. Limits: 128 records per document (no GC yet), 32 queued tasks per checkpoint; direct self-resolution rejects. Callback execution errors still roll back the interpreter transaction rather than producing ECMAScript rejection. No Promise constructor, general thenables, finally, Promise.all, async/await, Fetch API or guaranteed Google compatibility. Regression tests cover chaining, reaction order, rejection recovery, adoption, rollback, record limits and actual Lab 9. No new dependencies.

## 0.14 preview
- Native JavaScript function values, arrow functions (simple parameters, expression or block bodies), anonymous function expressions, nested functions and shared lexical function environments with bounded arena. Uncaptured call frames are reused; captured frames and function records are retained until document disposal. Transaction cloning preserves rollback. No full block scoping, hoisting, this/arguments binding, default/rest parameters, destructuring or garbage collection.
- Array.map/filter/reduce/forEach/some/every on existing immutable arrays; callback arguments and short-circuit behavior. Arrow callbacks work with the limited Promise and event APIs. Added regression tests for lexical environments, rollback, array methods, and actual embedded Lab 10. No new dependencies. Google compatibility remains unverified.

## 0.15 preview
- Native shared object/array identities in a bounded per-document arena with copy-on-write transaction snapshots. Property/index assignments (including nested paths, += and standalone ++/--), dense array push/pop/shift/unshift/reverse and length truncation. Callback iterations read current values with original length. JSON reads heap references and rejects cycles. Tests cover aliasing, rollback, cycles, callback mutation, Promise sharing and actual Lab 11.
- Limits: 512 collections per document, 128 entries per collection, no reclamation until page disposal, no sparse arrays, general expression assignment, prototypes, property descriptors, this, or full ECMAScript semantics. JSON property order remains sorted. No new dependencies. Fetch and Google compatibility remain unimplemented/unverified.

## 0.16 preview
- Native Promise.all, race, allSettled for dense arrays (max 16 entries), finally with pass-through and adoption of native promises, aggregation reactions via FIFO microtask queue. Empty race remains pending. Aggregate rejection settles once; subsequent results ignored. Tests cover order, rejection, empty inputs, limits and rollback; Lab 12 includes all/finally.
- Existing 128 Promise record / 32 microtask limits and transactional script errors remain. No constructor, general thenables/iterables, async/await, Fetch, unhandled-rejection events or garbage collection yet. Full ECMAScript compatibility is not claimed. No new dependencies.

## 0.17 preview
- Experimental native Fetch API: one URL string, same-origin HTTPS GET, no cookies, credentials, custom headers, request body or redirects; maximum 4 requests per document, 5-second request timeout, 16 KiB decoded body. HTTP error statuses are available via Response.status/ok; transport/policy failures reject. Response.url, bodyUsed, text(), json() supported. Body reads are single-use. No CORS, POST, streaming, AbortController, async/await, or standards-complete Fetch. Requests launch only after a successful interpreter transaction, on separate Rust worker threads; results delivered to the active document via channel. Discarded page cannot receive result; in-flight network work may finish independently. Network callback errors use existing transactional rollback, not standard JS exceptions; downstream promises may remain pending after a callback failure. Local lab has network disabled. Engine regression tests use synthetic responses (not live HTTP), URL policy test available via cargo test; actual Android network behavior remains to be tested. No new dependencies; existing reqwest used for HTTPS.

## 0.18 preview
- Native DOM: createTextNode, insertBefore, return values from appendChild/removeChild, scoped querySelector/querySelectorAll, closest, getElementsByTagName/ClassName, nodeType/nodeName/nodeValue, childNodes, firstChild/lastChild, parentNode and sibling access. Node collections are bounded snapshots, not live NodeLists. Existing selector and DOM limits remain.
- textContent replacement detaches previous child nodes instead of mutating an existing text node. Empty content removes children; direct text-node assignment is supported. Title lookup ignores detached elements. Safe data-* / aria-* attributes supported; scripts/resource attributes remain restricted.
- Tests cover identity, moves, text replacement, scoped queries, sibling access, invalid insertions, and actual Lab 14. No new dependencies. Fetch limitations remain; no full HTML5 parser or standard-complete Web API yet.

## 0.19 preview
- Rust layout geometry module: simple grid tracks in px, percentages, fr, auto (approximated as 1fr), bounded repeat; simple flex-grow proportional widths and basic table rows, separate row/column gaps. Tracks shrink on narrow screens instead of overflowing. Only single-block cells without nested frames qualify; complex children fall back to normal flow. Flex intrinsic sizing, wrap, reverse ordering, table spanning and shared column sizing are not implemented.
- Box model: asymmetric padding/margin, auto horizontal margins, min-width, percentage max-width, border-box/content-box, improved frame width and spacing. Text measurements and height remain approximate. Added geometry/HTML regression tests and visual Layout Lab inside JS Lab 15. No new dependencies. Android visual verification still required; modern websites remain partially supported.

## 0.20 preview
- Pure Rust GET form preparation module tested independently: connected controls in document order, disabled fieldsets (first legend exception), explicit submitters and implicit Enter submit, empty action uses document URL, stale selection validation, CRLF normalization, bounded form data. Removed DOM controls no longer submit. Named unsupported fields (including radio and multiple select) fail closed rather than silently dropping data. Password/file and POST remain unavailable; no full HTML form validation or radio editing. Disabled controls remain hidden in this experimental renderer.
- Offline HTML fixture integrates parser, CSS media queries/variables, grid, DOM, JSON, array references/callbacks, Promise and form preparation. This is an integration regression, not a live site compatibility score. Existing tests preserved. No new dependencies. Android visual and real-site testing remain required.

## 0.21 preview
- Native transaction-boundary mark-and-sweep for unreachable arrays, objects (including cycles), settled promises, anonymous functions and captured lexical environments. Monotonic collection/Promise/callback IDs avoid stale identifier reuse. Named global functions, global values, timers, DOM click handlers, ready callbacks and pending promises are roots. Pending promises are conservatively retained; responses and DOM nodes retain existing lifetime limits. No collection during an executing script, and existing per-transaction limits remain. JSON failure restores collection maps and allocation counter. Added regression tests for hundreds of transactions, cycles, closures, timers, event callbacks, pending fetch and stale completion IDs, ready callback order and rollback. No new dependencies. This is not a complete ECMAScript GC.

## 0.22 preview
- Explicit throw of supported JS values; try/catch (including optional catch binding)/finally, nested handlers, propagation across calls, scoped catch variable and escaping closures, finally completion precedence for return/break/continue/throw. Basic Error/TypeError/RangeError constructor and function forms produce plain name/message objects (no prototype, stack or instanceof). Explicit throws inside Promise reactions reject the next promise. Uncaught throws still roll back the whole transaction. Internal parser, policy, unsupported API and resource-budget failures remain uncatchable and skip finally; this is intentional, not full ECMAScript exceptions. JSON errors remain internal outside Response.json(). Tests for exception flow, closures, promise rejection, fatal error rollback and actual Lab 18. No new dependencies.

## 0.23 preview
- Explicit object prototypes, Object.create/getPrototypeOf/setPrototypeOf/hasOwn, bounded prototype lookup and cycle rejection. Ordinary objects have no built-in Object.prototype. Object.keys/values/entries and JSON omit nonenumerable class methods. Basic class declarations, new, constructor, instance methods, this, lexical this for arrows, instanceof, extends with inherited default constructor. No explicit derived constructors/super, static/private fields, accessors, class expressions, ordinary function constructors or full ECMAScript property descriptors. Prototype methods and constructor cycles participate in transaction-boundary GC. Regression tests cover property inheritance, own keys, cycles/rollback, class calls, lexical this and GC; actual Lab 19 verifies class result. No new dependencies.

## 0.24 preview
- Resumable async function declarations and anonymous async function expressions. Whole-statement await, single variable declaration/assignment with await, return await; resumes via FIFO Promise reactions (including primitive values) with saved token position and lexical environment. No replay or blocking network wait. Explicit throws and rejected awaits reject the returned promise. Suspended frames participate in GC. Tests cover order, multiple awaits, synthetic Fetch completion across transactions, rejection, return await, fatal rollback and actual Lab 20.
- Deliberately restricted subset: no async arrows/methods, top-level await, await nested inside expressions/loops/try blocks, destructuring, or full ECMAScript async semantics. Internal resource/policy errors remain fatal to the current transaction. Existing bounds apply; no new dependencies. Real Android network behavior still needs verification.
