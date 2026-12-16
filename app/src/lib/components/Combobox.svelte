<!-- A box to type in, with a list of choices that narrows as it is typed. -->
<script lang="ts">
	import Icon from './Icon.svelte';

	let {
		label,
		value = $bindable(''),
		options,
		placeholder
	}: {
		label: string;
		value?: string;
		options: string[];
		placeholder?: string;
	} = $props();

	const id = $props.id();

	let open = $state(false);
	/** The place in `shown` of the choice the arrow keys are on, or -1. */
	let active = $state(-1);
	let list = $state<HTMLUListElement>();

	// A value that is one of the choices already shows them all, to pick another.
	const shown = $derived.by(() => {
		const typed = value.trim().toLocaleLowerCase();
		if (!typed || options.some((option) => option.toLocaleLowerCase() === typed)) return options;
		return options.filter((option) => option.toLocaleLowerCase().includes(typed));
	});

	$effect(() => {
		if (open && active >= 0) list?.children[active]?.scrollIntoView({ block: 'nearest' });
	});

	function choose(option: string) {
		value = option;
		open = false;
		active = -1;
	}

	function keydown(event: KeyboardEvent) {
		if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
			event.preventDefault();
			if (!open) {
				open = true;
				return;
			}
			const last = shown.length - 1;
			active = event.key === 'ArrowDown' ? Math.min(active + 1, last) : Math.max(active - 1, 0);
		} else if (event.key === 'Enter' && open && active >= 0 && shown[active] !== undefined) {
			event.preventDefault();
			choose(shown[active]);
		} else if (event.key === 'Escape' && open) {
			event.preventDefault();
			open = false;
		}
	}
</script>

<div class="field">
	<label for={id}>{label}</label>
	<div class="box">
		<input
			{id}
			class="control"
			role="combobox"
			aria-expanded={open && shown.length > 0}
			aria-controls="{id}-list"
			aria-autocomplete="list"
			aria-activedescendant={open && active >= 0 ? `${id}-${active}` : undefined}
			autocomplete="off"
			{placeholder}
			{value}
			onfocus={() => (open = true)}
			onblur={() => {
				open = false;
				active = -1;
			}}
			onclick={() => (open = true)}
			oninput={(event) => {
				value = event.currentTarget.value;
				open = true;
				active = -1;
			}}
			onkeydown={keydown}
		/>
		<Icon name="chevron-down" size={20} />
		{#if open && shown.length > 0}
			<!-- Pressing a choice must not take the focus off the box before it is chosen. -->
			<ul id="{id}-list" role="listbox" aria-label={label} bind:this={list} onmousedown={(event) => event.preventDefault()}>
				{#each shown as option, index (option)}
					<li
						id="{id}-{index}"
						role="option"
						tabindex="-1"
						aria-selected={index === active}
						class:active={index === active}
						onclick={() => choose(option)}
						onkeydown={null}
					>
						{option}
					</li>
				{/each}
			</ul>
		{/if}
	</div>
</div>

<style>
	.field {
		display: flex;
		flex-direction: column;
		gap: 6px;
	}

	label {
		font-size: 15px;
		font-weight: 700;
	}

	.box {
		position: relative;
	}

	input.control {
		padding-right: 44px;
	}

	.box > :global(svg) {
		position: absolute;
		top: 26px;
		right: 12px;
		translate: 0 -50%;
		pointer-events: none;
	}

	/* A part of the screen, so it fits a short one with the keyboard up. */
	ul {
		position: absolute;
		z-index: 10;
		top: calc(100% + 4px);
		left: 0;
		right: 0;
		box-sizing: border-box;
		max-height: 40dvh;
		overflow-y: auto;
		overscroll-behavior: contain;
		margin: 0;
		padding: 4px;
		list-style: none;
		border: 1.5px solid var(--border);
		border-radius: 12px;
		background: #fff;
		box-shadow: 0 6px 20px rgb(20 33 61 / 0.14);
	}

	li {
		padding: 12px;
		border-radius: 8px;
		font-size: 16px;
		cursor: pointer;
	}

	li:hover,
	li.active {
		background: var(--page);
	}
</style>
