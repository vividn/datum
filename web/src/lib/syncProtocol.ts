// The messages between #lib/sync.ts (the page) and #lib/sync.worker.ts.

/** How one session went, as the wire crate reports it (`Report`). */
export interface SyncReport {
	label: string;
	id: string;
	added: boolean;
	redeemed: boolean;
	sent: number;
	/** Of `sent`, the fields' specs and the chain's own records (da_0b5g04v9); absent from a worker before them. */
	sent_specs?: number;
	sent_records?: number;
	got: number;
	conflicts: number;
	/** Ops received and refused, and the first one's why (da_immyclv1); absent from a worker before them. */
	refused?: number;
	refused_why?: string | null;
	/** Ops held waiting for an op before them, as the last apply left them, and what the first waits for. */
	held?: number;
	held_why?: string | null;
	/** Whether the state hashes agree; null with one copy ahead of the other (da-t3ey2). */
	verified: boolean | null;
	/** The verify in words. */
	verify: string;
	/** The round trip to the peer, ms, as its connection measured it. */
	rtt_ms?: number | null;
	/** It was no sync: this copy answered the peer's `sync diff` (da-n0ruf). */
	diffed: boolean;
	vector: Record<string, number>;
	/** The chain of one this copy left to redeem the invite, and the chain it joined (da-h7pnc). */
	left?: [string, string] | null;
	/**
	 * The two copies are on either side of a sync floor: only the chain's
	 * records moved, and this says which must update (da-52vdj).
	 */
	floor?: string | null;
	/**
	 * A join no member answered yet: kept as the database's pending join, which
	 * the leader redeems once one is online (da-4qpwf). Then `label` is the
	 * inviter's, as its link names it, and the rest is absent.
	 */
	pending?: true;
	/** What a member answered of a join it kept and did not admit (not holding the invite yet, paused), if one did. */
	said?: string | null;
}

/** What a ticket says of itself (the wire crate's `About`, da-l9kdr): never its secret. */
export interface TicketAbout {
	/** The inviting device's label. */
	from?: string;
	/** Its sync chain's id. */
	chain?: string;
	/** When the invite expires, unix seconds. */
	expires?: number;
	/** The inviting database's name (da-wm9wb). */
	db?: string;
	/** Whom the invite admits. */
	role?: 'member' | 'reader' | 'writer';
	/** A filtered reader's or writer's fields: a writer's may be none. */
	fields?: string[];
	/** An agent's code (da-bdyor): the label its copies join as. */
	agent?: string;
	/** An agent's code (da_jevdt48z): what its copies are sent, a sync filter's JSON, `{}` everything. */
	reads?: Record<string, unknown>;
	/** An agent's code: the person's grant to the vault, as the CLI's code carries it. Never in a join link. */
	vault?: Record<string, unknown>;
	/** Read, never written: whether the inviter's address names its relay, without which no other device reaches it. */
	relay?: boolean;
}

export type SyncRequest =
	| ({ id: number; db: string } & (
			| { op: 'start'; key: string; relay?: string; idle?: number; label: string; datum: string; schema: number; floor: number }
			| { op: 'dial'; addr: string; asked?: boolean }
			| { op: 'connect'; ticket: string; label?: string }
			/** Redeem the database's pending join, if a member answers: its report, or null with none (da-4qpwf). */
			| { op: 'redeem' }
			| { op: 'ticket'; secret: string; also?: string; about?: string }
			/** Why its endpoint holds no relay connection now (`why`), or null and the `url` of the one it holds (da-aw109, da_r50fo0he). */
			| { op: 'relayed' }
			/** What a ticket or join link says of itself (`TicketAbout`); needs no endpoint. */
			| { op: 'about'; ticket: string }
			/** Send `message` to the `datum sync login` `link` names, from an endpoint under `key` (da-mzqs4); needs no database's. */
			| { op: 'login'; link: string; key: string; relay?: string; message: string }
	  ))
	/** A CLI process the worker asked for (`run`), and how it went. */
	| { ran: number; result: { code: number; stdout: string; stderr: string } };

export type SyncEvent =
	/** The answer to request `id`. */
	| { id: number; ok: true; value: unknown }
	/** `busy`: a copy was in another session, no failure. */
	| { id: number; ok: false; error: string; busy?: boolean }
	/** Run `datum <argv>` for a session's store, and answer `{ ran }`. `peer`: whom the session is with, once it knows. */
	| { run: number; argv: string[]; stdin?: string; peer?: string }
	/** A session a peer dialed, which this endpoint served. */
	| { served: string; report: SyncReport }
	/** `peer`: who dialed, unless it failed before it connected. */
	| { served: string; error: string; busy?: boolean; peer?: string }
	/** `done` of the `of` ops a session of `db`'s received are applied (da-89ujs). */
	| { progress: string; done: number; of: number }
	/**
	 * A session `peer` dialed begins (`on`) or ends: the peer is online while it lasts (da-eglw0).
	 * `dialed`: one this endpoint dialed, past its handshake (da-6boja).
	 */
	| { serving: string; peer: string; on: boolean; dialed?: boolean }
	/** A redeem of `tried`'s pending join dialed `addr` and failed; `label` is the inviter's, where it is the one dialed (da_darmwrph). */
	| { tried: string; addr: string; label?: string; error: string; busy: boolean };
