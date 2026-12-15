/**
 * What only the app can see wrong with a new password, as an error code: the
 * server never gets the repeated one.
 */
export function repeatProblem(password: string, repeat: string): string | null {
	if (!password || !repeat) return 'empty_fields';
	return password === repeat ? null : 'password_mismatch';
}
