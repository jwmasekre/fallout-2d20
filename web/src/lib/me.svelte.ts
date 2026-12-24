import { api, type Me } from './api';

export const session = $state<{ me: Me | null }>({ me: null });

export async function refresh() {
	session.me = await api<Me>('GET', '/api/me');
	return session.me;
}
