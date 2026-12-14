/** Money as the server counts it, millionths of a dollar, rounded to cents. */
export function money(micros: number): string {
	return `$${(Math.round(micros / 10_000) / 100).toFixed(2)}`;
}
