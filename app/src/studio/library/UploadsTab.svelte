<!--
The Uploads tab of the library: the slot for ticket 11 (the person's own pictures for prints and
logos, kept in the project). Ticket 11 replaces this file. Until then it says what comes.
-->
<script lang="ts">
  import { t } from '../../i18n/i18n.svelte.js';
  import LaterTab from './LaterTab.svelte';
</script>

<LaterTab motif="thimble" text={t('library.uploadsLater')} />
