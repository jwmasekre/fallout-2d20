// what `crates/server/src/shops.rs` says about stores and trades
export type Trade = { id: number; store: string; character: string; summary: string; state: 'pending' | 'approved' | 'declined'; caps: number; message: string };
export type Stores = { name: string; stores: { id: string; name: string; keeper: string; about: string }[]; trades: Trade[] };
export type Mine = { key: string; kind: string; name: string; quantity: number; value: number };
export type Inside = {
	name: string;
	caps: number;
	shop: {
		id: string;
		name: string;
		keeper: string;
		about: string;
		caps: number;
		free: boolean;
		lines: { key: string; kind: string; name: string; rarity: number | null; quantity: number; price: number }[];
	};
	mine: Mine[];
	trades: Trade[];
};
export type Sum = { buying: number; selling: number; caps: number; free: boolean; problem: string | null; trade: Trade | null };
export type Request = {
	id: number;
	character: string;
	player: string;
	store: string;
	note: string;
	summary: string;
	lines: { buying: boolean; name: string; count: number; each: number }[];
	buying: number;
	selling: number;
	character_caps: number;
	store_caps: number;
	prices: { name: string; caps: number }[];
	haggling: string[];
	problem: string | null;
};

export const kinds: [string, string][] = [
	['weapons', 'weapons'],
	['ammo', 'ammunition'],
	['apparel', 'apparel'],
	['consumables', 'consumables'],
	['gear', 'gear'],
	['weapon_mods', 'weapon mods'],
	['apparel_mods', 'apparel mods'],
	['robot_modules', 'robot modules'],
	['materials', 'materials'],
	['text', 'other things']
];

/** "pays 45 caps", "gets 12 caps" */
export const paid = (caps: number) => (caps === 0 ? 'no caps change hands' : caps > 0 ? `pays ${caps} caps` : `gets ${-caps} caps`);
export const youPay = (caps: number) => (caps === 0 ? 'no caps change hands' : caps > 0 ? `you pay ${caps} caps` : `you get ${-caps} caps`);
