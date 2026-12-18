// The fields list as a popup that chooses a field (da_lib652vs), as a function anyone can call, mounted the way
// `confirm.ts` mounts its dialogs: the field tapped, or null for the ×, Escape, the backdrop or a back.
// vividn, 2026-12-17: «we can use this in lots of different places as a popup modal widget for selecting a field».

import { mount, unmount } from 'svelte';
import FieldPickerSheet from './layout/FieldPickerSheet.svelte';

/** A field chosen from the list, read only (no «track something new») unless `readonly` is false. */
export function pickField(title = 'Choose a field', readonly = true): Promise<string | null> {
	return new Promise((resolve) => {
		const sheet = mount(FieldPickerSheet, {
			target: document.body,
			props: {
				title,
				readonly,
				onclose: (field) => {
					unmount(sheet);
					resolve(field);
				}
			}
		});
	});
}
