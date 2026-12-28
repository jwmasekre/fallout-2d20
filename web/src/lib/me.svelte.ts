import { api, type Me } from './api';
import { paint, themes } from './theme';

export const session = $state<{ me: Me | null }>({ me: null });

export async function refresh() {
	session.me = await api<Me>('GET', '/api/me');
	// (signed out, the page stays as it was)
	if (session.me.user) paint(session.me.user.theme ?? themes[0], session.me.user.palette);
	return session.me;
}
