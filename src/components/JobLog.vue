<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue';
import { t } from '../i18n.ts';
import { client, jobs, jobId, refresh } from '../store.ts';
import type { JobStatus } from '../types.ts';

const lines = ref<Record<string, string[]>>({});
const selected = ref('');
let source: EventSource | null = null;

const running = computed(() => jobs.value.find((job) => job.state === 'running') ?? null);
const selectedJob = computed(() => jobs.value.find((job) => jobId(job) === selected.value) ?? null);

watch(running, (job) => {
  if (job && !selected.value) selected.value = jobId(job);
});

watch(selected, (id) => {
  source?.close();
  source = null;
  if (!id || !client.value) return;
  source = new EventSource(client.value.eventsUrl(id));
  source.onmessage = (event) => {
    try {
      const payload = JSON.parse(event.data) as { line?: string; message?: string };
      const text = payload.line ?? payload.message;
      if (!text) return;
      const current = lines.value[id] ?? [];
      lines.value = { ...lines.value, [id]: [...current.slice(-300), text] };
    } catch {
      /* ignore malformed events */
    }
  };
});

function statusOf(job: JobStatus): string {
  return job.state === 'done' ? t('sign.done') : job.state === 'failed' ? t('sign.failed') : job.state === 'cancelled' ? t('sign.cancelled') : job.phase;
}

async function clear(): Promise<void> {
  jobs.value = [];
  lines.value = {};
  await refresh();
}

onUnmounted(() => source?.close());
</script>

<template>
  <section class="panel joblog">
    <div class="panel-head">
      <h3>{{ t('job.title') }}</h3>
      <button class="link" @click="clear">{{ t('job.clear') }}</button>
    </div>
    <p v-if="!jobs.length" class="muted">{{ t('job.empty') }}</p>
    <div v-else class="joblog-body">
      <ul class="job-list">
        <li v-for="job in jobs" :key="jobId(job)" :class="{ selected: selected === jobId(job) }" @click="selected = jobId(job)">
          <span class="job-state" :class="job.state">{{ statusOf(job) }}</span>
          <span class="muted">{{ jobId(job) }}</span>
          <span v-if="job.percent" class="job-percent">{{ job.percent }}%</span>
        </li>
      </ul>
      <div class="job-output">
        <div class="progress"><div :style="{ width: `${selectedJob?.percent ?? 0}%` }"></div></div>
        <pre v-if="selected">{{ (lines[selected] ?? []).join('\n') }}</pre>
        <p v-else class="muted">{{ t('job.log') }}</p>
      </div>
    </div>
  </section>
</template>


