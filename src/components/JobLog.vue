<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { t } from '../i18n.ts';
import { jobs, jobId, refresh } from '../store.ts';
import type { JobStatus } from '../types.ts';

const selected = ref('');

const running = computed(() => jobs.value.find((job) => job.state === 'running') ?? null);
const selectedJob = computed(() => jobs.value.find((job) => jobId(job) === selected.value) ?? null);

watch(running, (job) => {
  if (job && !selected.value) selected.value = jobId(job);
});

const lines = computed(() => selectedJob.value?.lines ?? selectedJob.value?.diagnostics ?? []);

function statusOf(job: JobStatus): string {
  return job.state === 'done' ? t('sign.done') : job.state === 'failed' ? t('sign.failed') : job.state === 'cancelled' ? t('sign.cancelled') : job.phase;
}

async function clear(): Promise<void> {
  jobs.value = [];
  selected.value = '';
  await refresh();
}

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
        <pre v-if="selected">{{ lines.join('\n') }}</pre>
        <p v-else class="muted">{{ t('job.log') }}</p>
      </div>
    </div>
  </section>
</template>


