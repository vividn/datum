<!--
	The fields list as a popup (da_lib652vs): FieldPicker in a Sheet, read only unless told, which `pickField`
	(#lib/fieldPicker.ts) mounts. A row tapped is `onclose`'s field; the ×, Escape, the backdrop or a back are null.
	Its sort, view and zoom are this opening's alone.
-->
<script lang="ts">
	import Sheet from '#lib/Sheet.svelte';
	import FieldPicker from './FieldPicker.svelte';

	let { title, readonly = true, onclose }: { title: string; readonly?: boolean; onclose: (field: string | null) => void } = $props();
	let settings = $state<Record<string, unknown>>({});
</script>

<Sheet {title} open widget data-field-picker onclose={() => onclose(null)}>
	<FieldPicker {readonly} {settings} onchange={(moved) => (settings = { ...settings, ...moved })} onpick={(field) => onclose(field)} />
</Sheet>
