<script lang="ts">
  import { api } from "../lib/api";
  import { categoryChain, categoryOptions, categoryPath } from "../lib/data.svelte";
  import type { Category } from "../lib/types";
  import Dialog from "./Dialog.svelte";

  let { category }: { category?: Category } = $props();

  const start = () => ({
    name: category?.name ?? "",
    parent: category?.parent_id ?? "",
    archived: category?.archived ?? false,
  });
  let form = $state(start());

  // a category can't go inside itself or anything under it
  const parents = $derived(
    categoryOptions(
      (c) =>
        (!c.archived || c.id === category?.parent_id) &&
        !categoryChain(c.id).some((above) => above.id === category?.id),
    ),
  );

  async function save() {
    if (!form.name.trim()) throw new Error("Give the category a name.");
    const parent = form.parent || null;
    if (!category) {
      await api.addCategory(form.name, parent);
      return "Category added";
    }
    if (form.name.trim() !== category.name) await api.renameCategory(category.id, form.name);
    if (parent !== category.parent_id) await api.moveCategory(category.id, parent);
    if (form.archived !== category.archived) await api.archiveCategory(category.id, form.archived);
    return "Category saved";
  }

  async function remove() {
    if (!category || !confirm(`Delete ${categoryPath(category.id)}?`)) return null;
    await api.deleteCategory(category.id);
    return "Category deleted";
  }
</script>

<Dialog
  title={category ? "Edit category" : "Add category"}
  submit={category ? "Save changes" : "Add category"}
  {save}
  remove={category ? remove : undefined}
>
  <label>Name <input bind:value={form.name} autocomplete="off" /></label>
  <label>
    Inside
    <select bind:value={form.parent}>
      <option value="">Nothing (top level)</option>
      {#each parents as { id, path } (id)}<option value={id}>{path}</option>{/each}
    </select>
  </label>
  {#if category}
    <label class="check">
      <input type="checkbox" bind:checked={form.archived} />
      Archived, so it can't be picked for new expenses
    </label>
  {/if}
</Dialog>
