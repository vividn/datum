/* tslint:disable */
/* eslint-disable */
/**
 * The `ReadableStreamType` enum.
 *
 * *This API requires the following crate features to be activated: `ReadableStreamType`*
 */

type ReadableStreamType = "bytes";

export class IntoUnderlyingByteSource {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    cancel(): void;
    pull(controller: ReadableByteStreamController): Promise<any>;
    start(controller: ReadableByteStreamController): void;
    readonly autoAllocateChunkSize: number;
    readonly type: ReadableStreamType;
}

export class IntoUnderlyingSink {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    abort(reason: any): Promise<any>;
    close(): Promise<any>;
    write(chunk: any): Promise<any>;
}

export class IntoUnderlyingSource {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    cancel(): void;
    pull(controller: ReadableStreamDefaultController): Promise<any>;
}

/**
 * One database's endpoint, and the CLI that is its store.
 */
export class Node {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The next session arriving, on a new connection or one kept
     * (da-3jcth); `undefined` once the endpoint closed.
     */
    accept(): Promise<Pending | undefined>;
    /**
     * Where a peer reaches this endpoint, as the JSON `sync_peers` keeps.
     */
    addr(): string;
    /**
     * Bind the endpoint whose key is `key` (hex, `datum sync
     * endpoint-key`), on n0's relays or the one `relay` names. `datum`
     * `schema` and `floor` are what the CLI runs (`sync status --json`'s
     * `this`).
     * `idle` is `DATUM_SYNC_TIMEOUT_S` for a page's tests, every node's.
     */
    static bind(key: string, relay: string | null | undefined, idle: number | null | undefined, label: string, datum: string, schema: number, floor: number, run: Function, progress: Function, serving: Function, tried: Function): Promise<Node>;
    close(): Promise<void>;
    /**
     * `datum sync chain join [--label]`: keep `ticket` as this database's
     * pending join, as `label`, which the admit records, and try it once
     * for a few seconds an address (da-4qpwf). Admitted, it syncs and its
     * report says so; kept ([`join_kept`]), the report is `{"pending": true,
     * "label": <the inviter's>, "said": <what a member answered>}`
     * and the leader redeems it later ([`Node::redeem_pending`]). A copy
     * that may not join is refused before anything is kept, and a member's
     * refusal ends the join with its words.
     */
    connect(ticket: string, label?: string | null): Promise<string>;
    /**
     * Sync with the peer at `addr` (the JSON `sync_peers` keeps); the
     * report, as JSON. A session the peer dialed before this one is past its
     * handshake ends it ([`Dialing`]), and it fails as busy.
     * `asked`, a person waiting (the first sync after a load, one asked
     * for): the member is reached in [`Asked`]'s few seconds from its turn,
     * as `datum sync`'s, not in the idle limit (da-612uv). One refused as
     * busy, or given way, fails with `busy` set, as [`Node::serve`]'s.
     */
    dial(addr: string, asked: boolean): Promise<string>;
    id(): string;
    /**
     * Redeem this database's pending join, if it holds one a member has not
     * refused for good, as it was asked to join (da-4qpwf): `null` with none.
     * A refusal no retry changes is kept on the join, and ends its retries.
     */
    redeemPending(): Promise<string>;
    /**
     * The relay it holds a connection to, if it holds one.
     */
    relay(): string | undefined;
    /**
     * Serve `pending`; its report, as JSON. A session refused as busy
     * fails with `busy` set on its error: no failure (da_immyclv1). An
     * error's `peer` is who dialed, where it connected: sessions served
     * overlap, so the page can't tell from `serving` (da_ecdf3nw4).
     */
    serve(pending: Pending): Promise<string>;
    /**
     * The ticket for an invite whose secret is `secret` — this endpoint's
     * address, then `also`'s (a JSON list of addresses, a chain's members),
     * and `about` (JSON, [`About`]). This address names the relay once the
     * endpoint has reached it, which [`bind`] waits only 10 s for and a
     * loaded machine can miss: a bare address, which no redeemer reaches
     * without discovery (da-kfhty).
     */
    ticket(secret: string, also?: string | null, about?: string | null): Promise<string>;
    /**
     * Why this endpoint holds no connection to its relay now, in words, or
     * `undefined` while it holds one: the sync grid's dot for this device
     * (da-aw109), and what the Sync pane says beside «not connected»
     * (da_r50fo0he).
     */
    unrelayed(): string | undefined;
}

/**
 * A session arriving, not yet served ([`accept`]).
 */
export class Pending {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
}

/**
 * What a ticket or join link says of itself ([`About`], as JSON): what a
 * page asks before it redeems one (da-l9kdr). Never the secret. `relay`
 * says whether the inviter's address names its relay: one that does not,
 * made before the page reached it, no other device reaches (da-y9voq).
 */
export function about(ticket: string): string;

/**
 * Sign a waiting `datum sync login` in (da-mzqs4): send `message`, the
 * account sealed to its device key, to the CLI `link` names, from an
 * endpoint of its own under `key` (hex, fresh), on n0's relays or `relay`.
 * Its refusal is the error.
 */
export function login(link: string, key: string, relay: string | null | undefined, message: string): Promise<void>;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_node_free: (a: number, b: number) => void;
    readonly __wbg_pending_free: (a: number, b: number) => void;
    readonly about: (a: number, b: number, c: number) => void;
    readonly login: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => number;
    readonly node_accept: (a: number) => number;
    readonly node_addr: (a: number, b: number) => void;
    readonly node_bind: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number, n: number, o: number) => number;
    readonly node_close: (a: number) => number;
    readonly node_connect: (a: number, b: number, c: number, d: number, e: number) => number;
    readonly node_dial: (a: number, b: number, c: number, d: number) => number;
    readonly node_id: (a: number, b: number) => void;
    readonly node_redeemPending: (a: number) => number;
    readonly node_relay: (a: number, b: number) => void;
    readonly node_serve: (a: number, b: number) => number;
    readonly node_ticket: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => number;
    readonly node_unrelayed: (a: number, b: number) => void;
    readonly __wbg_intounderlyingbytesource_free: (a: number, b: number) => void;
    readonly __wbg_intounderlyingsink_free: (a: number, b: number) => void;
    readonly __wbg_intounderlyingsource_free: (a: number, b: number) => void;
    readonly intounderlyingbytesource_autoAllocateChunkSize: (a: number) => number;
    readonly intounderlyingbytesource_cancel: (a: number) => void;
    readonly intounderlyingbytesource_pull: (a: number, b: number) => number;
    readonly intounderlyingbytesource_start: (a: number, b: number) => void;
    readonly intounderlyingbytesource_type: (a: number) => number;
    readonly intounderlyingsink_abort: (a: number, b: number) => number;
    readonly intounderlyingsink_close: (a: number) => number;
    readonly intounderlyingsink_write: (a: number, b: number) => number;
    readonly intounderlyingsource_cancel: (a: number) => void;
    readonly intounderlyingsource_pull: (a: number, b: number) => number;
    readonly ring_core_0_17_14__bn_mul_mont: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly __wasm_bindgen_func_elem_15923: (a: number, b: number, c: number, d: number) => void;
    readonly __wasm_bindgen_func_elem_15925: (a: number, b: number, c: number, d: number) => void;
    readonly __wasm_bindgen_func_elem_7209: (a: number, b: number, c: number) => void;
    readonly __wasm_bindgen_func_elem_4690: (a: number, b: number, c: number) => void;
    readonly __wasm_bindgen_func_elem_8922: (a: number, b: number, c: number) => void;
    readonly __wasm_bindgen_func_elem_7008: (a: number, b: number) => void;
    readonly __wasm_bindgen_func_elem_8122: (a: number, b: number) => void;
    readonly __wasm_bindgen_func_elem_8183: (a: number, b: number) => void;
    readonly __wasm_bindgen_func_elem_15779: (a: number, b: number) => void;
    readonly __wbindgen_export: (a: number, b: number) => number;
    readonly __wbindgen_export2: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_export3: (a: number) => void;
    readonly __wbindgen_export4: (a: number, b: number) => void;
    readonly __wbindgen_add_to_stack_pointer: (a: number) => number;
    readonly __wbindgen_export5: (a: number, b: number, c: number) => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
