<!-- Admin: who uses the app and what each person costs, over a period. -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { api } from '#lib/api.ts';
	import Failed from '#lib/components/Failed.svelte';
	import Field from '#lib/components/Field.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import Select from '#lib/components/Select.svelte';
	import { money } from '#lib/format.ts';
	import { t } from '#lib/i18n/index.ts';
	import { language } from '#lib/i18n/language.svelte.ts';
	import { dateLocale, periodLabel, range, todayUtc, type Mode } from '#lib/period.ts';
	import { seen } from '#lib/seen.ts';

	interface Listed {
		id: string;
		username: string;
		suspended: boolean;
		last_seen_at: string | null;
		cost_micros: number;
		limit_micros: number;
	}

	const modes = ['day', 'week', 'month', 'year', 'custom'] as const;
	/** The share of the monthly limit that one day may use. */
	const DAILY = 0.05;

	const today = todayUtc();
	let mode = $state<Mode | 'custom'>('month');
	let offset = $state(0);
	let from = $state(range('month', 0, today)[0]);
	let to = $state(today);
	let query = $state('');
	let filter = $state('all');
	let order = $state('high');

	let users = $state<Listed[]>();
	let failed = $state(false);

	const period = $derived<[string, string]>(
		mode === 'custom' ? [from, to] : range(mode, offset, today)
	);

	// An answer to an older choice of period must not replace the newer one.
	let asked = 0;
	$effect(() => {
		const [start, end] = period;
		const mine = ++asked;
		api<Listed[]>('GET', `/api/admin/users?from=${start}&to=${end}`).then(
			(answer) => {
				if (mine === asked) users = answer;
			},
			() => {
				if (mine === asked) failed = true;
			}
		);
	});

	function pick(next: (typeof modes)[number]) {
		mode = next;
		offset = 0;
	}

	// A range that ends before it starts is not possible: the other end follows.
	function setFrom(value: string) {
		from = value;
		if (value > to) to = value;
	}
	function setTo(value: string) {
		to = value;
		if (value < from) from = value;
	}

	const sorts: Record<string, (a: Listed, b: Listed) => number> = {
		high: (a, b) => b.cost_micros - a.cost_micros,
		low: (a, b) => a.cost_micros - b.cost_micros,
		name: (a, b) => a.username.localeCompare(b.username),
		seen: (a, b) =>
			(b.last_seen_at ? Date.parse(b.last_seen_at) : -Infinity) -
			(a.last_seen_at ? Date.parse(a.last_seen_at) : -Infinity)
	};

	const listed = $derived(
		(users ?? [])
			.filter(
				(user) =>
					(filter === 'all' || (filter === 'suspended') === user.suspended) &&
					user.username.toLocaleLowerCase().includes(query.trim().toLocaleLowerCase())
			)
			.sort(sorts[order])
	);

	/** Only the running day and month have a limit to compare with. */
	function ofLimit(user: Listed): string {
		if (offset !== 0) return '';
		if (mode === 'month') return t('of_amount', { amount: money(user.limit_micros) });
		if (mode === 'day') return t('of_amount', { amount: money(user.limit_micros * DAILY) });
		return '';
	}

	const options = (group: string, keys: string[]) =>
		keys.map((key) => ({ value: key, label: t(`${group}.${key}`) }));
</script>

<ScreenHeader
	title={t('users')}
	backLabel={t('back_to_account')}
	onback={() => goto('/account')}
/>

{#if failed}
	<Failed />
{:else}
	<div class="controls">
		<div class="modes" role="group" aria-label={t('period')}>
			{#each modes as each (each)}
				<button
					type="button"
					class:on={mode === each}
					aria-pressed={mode === each}
					onclick={() => pick(each)}
				>
					{t(`period.${each}`)}
				</button>
			{/each}
		</div>
		{#if mode === 'custom'}
			<div class="dates">
				<Field label={t('from')} type="date" max={today} bind:value={() => from, setFrom} />
				<Field label={t('to')} type="date" max={today} bind:value={() => to, setTo} />
			</div>
		{:else}
			<div class="stepper">
				<button type="button" aria-label={t('earlier')} onclick={() => (offset -= 1)}>
					<Icon name="chevron-left" />
				</button>
				<b aria-live="polite">{periodLabel(mode, offset, today, dateLocale(language.code))}</b>
				<button
					type="button"
					aria-label={t('later')}
					disabled={offset >= 0}
					onclick={() => (offset += 1)}
				>
					<Icon name="chevron-right" />
				</button>
			</div>
		{/if}
		<Field
			label={t('search_users')}
			hideLabel
			type="search"
			placeholder={t('search_users')}
			bind:value={query}
		/>
		<div class="selects">
			<Select
				label={t('show')}
				hideLabel
				options={options('filter', ['all', 'active', 'suspended'])}
				bind:value={filter}
			/>
			<Select
				label={t('order_by')}
				hideLabel
				options={options('sort', ['high', 'low', 'name', 'seen'])}
				bind:value={order}
			/>
		</div>
	</div>

	<div class="list">
		{#each listed as user (user.id)}
			<button type="button" class="user" onclick={() => goto(`/admin/users/${user.id}`)}>
				<span class="who">
					<b>{user.username}</b>
					<span class:suspended={user.suspended}>
						{user.suspended ? t('status_suspended') : seen(user.last_seen_at)}
					</span>
				</span>
				<span class="cost">
					<b>{money(user.cost_micros)}</b>
					<span>{ofLimit(user)}</span>
				</span>
			</button>
		{/each}
		{#if users && listed.length === 0}<p>{t('no_users')}</p>{/if}
	</div>
{/if}

<style>
	.controls {
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 4px 16px 12px;
	}

	.modes {
		display: flex;
		gap: 4px;
	}

	.modes button {
		flex: 1;
		min-width: 0;
		min-height: 44px;
		padding: 0;
		border: 1.5px solid var(--border);
		border-radius: 10px;
		background: #fff;
		font-size: 14px;
		font-weight: 700;
	}

	.modes button.on {
		border-color: var(--accent);
		background: var(--accent);
		color: #fff;
	}

	.stepper {
		display: flex;
		align-items: center;
		gap: 8px;
	}

	.stepper b {
		flex: 1;
		text-align: center;
		font-size: 16px;
	}

	.stepper button {
		flex: none;
		display: flex;
		align-items: center;
		justify-content: center;
		width: 48px;
		height: 44px;
		border: 1.5px solid var(--border);
		border-radius: 12px;
		background: #fff;
	}

	.stepper button:disabled {
		opacity: 0.4;
	}

	.dates,
	.selects {
		display: flex;
		gap: 10px;
	}

	.dates > :global(label),
	.selects > :global(label) {
		flex: 1;
		min-width: 0;
	}

	.list {
		flex: 1;
		border-top: 1px solid var(--row-border);
	}

	.user {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		width: 100%;
		min-height: 68px;
		padding: 10px 16px;
		border-bottom: 1px solid var(--row-border);
		background: #fff;
		text-align: left;
	}

	.user b {
		font-size: 18px;
	}

	.who,
	.cost {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.who {
		min-width: 0;
		overflow-wrap: anywhere;
	}

	.cost {
		flex: none;
		align-items: flex-end;
	}

	.who span {
		color: var(--muted);
		font-size: 14px;
	}

	.who span.suspended {
		color: var(--danger);
	}

	.cost span {
		color: var(--muted);
		font-size: 13px;
	}

	p {
		margin: 0;
		padding: 24px 16px;
		color: var(--muted);
	}
</style>
