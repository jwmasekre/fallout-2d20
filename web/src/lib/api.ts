import type { Palette } from './theme';
export type Account = {
	id: string;
	name: string;
	username: string | null;
	google: string | null;
	password: boolean;
	gm: boolean;
	player_id: string | null;
	theme: string | null;
	/** Those of the theme "custom". */
	palette: Palette | null;
	/** May open the sourcebook PDFs. */
	books: boolean;
};
export type Me = { user: Account | null; google: boolean; ready: boolean; version: string; source: string };
export type Named = { id: string; name: string };
export type Character = {
	id: string;
	name: string;
	origin: string;
	level: number;
	ready: boolean;
	player: Named;
	party: Named;
};
export type Version = { id: number; author: string; created: number; name: string; level: number };
export type Invite = { reset: boolean; gm: boolean; player: string | null; username: string | null };
export type Overview = {
	accounts: {
		id: string;
		name: string;
		gm: boolean;
		disabled: boolean;
		google: boolean;
		password: boolean;
		player_id: string | null;
		books: boolean;
		parties: string[];
	}[];
	invites: { id: string; reset: boolean; gm: boolean; player_id: string | null; user_id: string | null; expires: number }[];
	keys: { id: string; name: string; created: number; last_used: number | null }[];
	players: Named[];
	parties: Named[];
};
export type Books = { books: { id: number; title: string; offset: number; file: string | null }[]; folder: string | null };
export type Deleted = { id: string; name: string; author: string; deleted: number };

export class ApiError extends Error {
	constructor(
		public status: number,
		message: string
	) {
		super(message);
	}
}

export async function api<T = unknown>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', path: string, body?: unknown): Promise<T> {
	let answer: Response;
	try {
		answer = await fetch(path, {
			method,
			headers: { 'content-type': 'application/json' },
			body: body === undefined ? undefined : JSON.stringify(body)
		});
	} catch {
		throw new ApiError(0, "can't reach the server: are you online?");
	}
	const value = await answer.json().catch(() => null);
	if (!answer.ok) throw new ApiError(answer.status, value?.error ?? `the server answered ${answer.status}`);
	return value as T;
}

export const words = (e: unknown) => (e instanceof Error ? e.message : String(e));

export const when = (seconds: number) => new Date(seconds * 1000).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });

/** Off to Google; it comes back to /auth/google/callback. */
export async function google(body: { invite?: string; add?: boolean } = {}) {
	const { url } = await api<{ url: string }>('POST', '/api/google/start', body);
	location.href = url;
}
