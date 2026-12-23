<!--
The Uploads tab of the library (v2 ticket 11): the person's own pictures, kept in the project
(UploadsList: Upload image, the size of each and of all of them, Delete image). The Prints tab makes
a print or a logo of an upload.
-->
<script lang="ts">
  import type { EngineStore } from '../../engine.svelte.js';
  import UploadsList from '../../look/UploadsList.svelte';

  let { engine }: { engine: EngineStore } = $props();
</script>

<UploadsList {engine} upload />
