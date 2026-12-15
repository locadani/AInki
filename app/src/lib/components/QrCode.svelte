<!-- A QR code, drawn here: the text never leaves the phone. -->
<script lang="ts">
	import QRCode from 'qrcode';

	let { value, label }: { value: string; label: string } = $props();

	// The empty margin around a code that scanners need.
	const MARGIN = 3;

	const code = $derived.by(() => {
		const { modules } = QRCode.create(value, { errorCorrectionLevel: 'M' });
		let path = '';
		for (let y = 0; y < modules.size; y++) {
			// One rectangle for each run of dark squares in a row.
			for (let x = 0; x < modules.size; x++) {
				if (!modules.get(y, x)) continue;
				let end = x;
				while (end + 1 < modules.size && modules.get(y, end + 1)) end++;
				path += `M${x} ${y}h${end - x + 1}v1h-${end - x + 1}z`;
				x = end;
			}
		}
		return { size: modules.size, path };
	});
</script>

<div class="box">
	<svg
		width="240"
		height="240"
		viewBox="{-MARGIN} {-MARGIN} {code.size + 2 * MARGIN} {code.size + 2 * MARGIN}"
		shape-rendering="crispEdges"
		role="img"
		aria-label={label}
	>
		<path d={code.path} fill="#000" />
	</svg>
</div>

<style>
	.box {
		align-self: center;
		padding: 12px;
		border: 1px solid #dde2ea;
		border-radius: 18px;
		background: #fff;
	}

	svg {
		display: block;
	}
</style>
