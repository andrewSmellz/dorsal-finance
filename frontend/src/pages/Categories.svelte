<script lang="ts">
  import { data, ui } from "../lib/data.svelte";
  import type { Category } from "../lib/types";

  function flatten(parent: string | null, depth: number): { category: Category; depth: number }[] {
    return data.categories
      .filter((c) => c.parent_id === parent)
      .flatMap((category) => [{ category, depth }, ...flatten(category.id, depth + 1)]);
  }
  const rows = $derived(flatten(null, 0));
</script>

<div class="head">
  <div>
    <h1>Categories</h1>
    <p class="muted">Select one to rename, move, archive or delete it.</p>
  </div>
  <button type="button" onclick={() => (ui.dialog = { type: "category" })}>Add category</button>
</div>
<ul class="tree">
  {#each rows as { category, depth } (category.id)}
    <li>
      <button
        type="button"
        class={{ archived: category.archived }}
        style:--depth={depth}
        onclick={() => (ui.dialog = { type: "category", category })}
      >
        {category.name}{category.archived ? " (archived)" : ""}
      </button>
    </li>
  {/each}
</ul>
