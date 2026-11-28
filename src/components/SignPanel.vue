<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { t } from '../i18n.ts';
import { adapter, client, certs, incomingIpa, jobs, jobId, trackJob, inspectResult, refresh } from '../store.ts';
import type { SignConfig } from '../types.ts';
import { validateSignConfig } from '../domain/sign.ts';
import JobLog from './JobLog.vue';

const config = ref<SignConfig>({
  ipaPath: '',
  outputPath: '',
  identityMode: 'certificate',
  certId: '',
  bundleId: '',
  bundleName: '',
  bundleVersion: '',
  minVersion: '',
  removeExtensions: false,
  removeWatch: false,
  enableDocs: false,
  force: false,
});
const error = ref('');
const busy = ref(false);
const activeJob = computed(() => jobs.value.find((job) => job.state === 'running') ?? null);

watch(incomingIpa, (path) => {
  if (path) config.value.ipaPath = path;
});
watch(certs, (items) => {
  if (!items.some((item) => item.id === config.value.certId)) config.value.certId = items[0]?.id ?? '';
}, { immediate: true });

async function pickIpa(): Promise<void> {
  const path = await adapter.value?.pickIpa();
  if (path) config.value.ipaPath = path;
}

async function pickOutput(): Promise<void> {
  const name = config.value.ipaPath.split(/[\\/]/).pop()?.replace(/\.ipa$/i, '') || 'signed';
  const path = await adapter.value?.saveIpa(`${name}-signed.ipa`);
  if (path) config.value.outputPath = path;
}

async function inspect(): Promise<void> {
  if (!config.value.ipaPath || !client.value) return;
  try {
    inspectResult.value = await client.value.inspect(config.value.ipaPath);
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause);
  }
}

async function start(): Promise<void> {
  const problem = validateSignConfig(config.value);
  if (problem) {
    error.value = t(problem);
    return;
  }
  error.value = '';
  busy.value = true;
  try {
    const current = config.value;
    const { jobId: id } = await client.value!.sign({
      ipa_path: current.ipaPath,
      output_path: current.outputPath,
      identity_mode: current.identityMode,
      cert_id: current.identityMode === 'certificate' ? current.certId : undefined,
      bundle_id: current.bundleId.trim() || undefined,
      bundle_name: current.bundleName.trim() || undefined,
      bundle_version: current.bundleVersion.trim() || undefined,
      min_version: current.minVersion.trim() || undefined,
      remove_extensions: current.removeExtensions,
      remove_watch: current.removeWatch,
      enable_docs: current.enableDocs,
      force: current.force,
    });
    trackJob(id);
    await refresh();
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    busy.value = false;
  }
}

async function cancel(): Promise<void> {
  const job = activeJob.value;
  if (!job) return;
  try {
    await client.value?.cancel(jobId(job));
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause);
  }
}
</script>

<template>
  <div class="panel-stack">
    <section class="panel">
      <div class="panel-head">
        <h2>{{ t('sign.title') }}</h2>
        <span class="notice">{{ t('sign.originalSafe') }}</span>
      </div>

      <div class="field">
        <label>{{ t('sign.ipa') }}</label>
        <div class="row">
          <input v-model="config.ipaPath" :placeholder="t('sign.ipa')" spellcheck="false" />
          <button size="small" @click="pickIpa">{{ t('sign.browse') }}</button>
          <button size="small" @click="inspect">Inspect</button>
        </div>
      </div>

      <div class="field">
        <label>{{ t('sign.output') }}</label>
        <div class="row">
          <input v-model="config.outputPath" :placeholder="t('sign.output')" spellcheck="false" />
          <button size="small" @click="pickOutput">{{ t('sign.browse') }}</button>
        </div>
      </div>

      <div class="field">
        <label>{{ t('sign.identity') }}</label>
        <div class="row segmented">
          <label><input v-model="config.identityMode" type="radio" value="certificate" /> {{ t('sign.certMode') }}</label>
          <label><input v-model="config.identityMode" type="radio" value="adhoc" /> {{ t('sign.adhocMode') }}</label>
        </div>
      </div>

      <div v-if="config.identityMode === 'certificate'" class="field">
        <label>{{ t('sign.cert') }}</label>
        <select v-model="config.certId">
          <option value="">{{ t('sign.noCert') }}</option>
          <option v-for="cert in certs" :key="cert.id" :value="cert.id">{{ cert.label || cert.subject || cert.id }}</option>
        </select>
      </div>

      <div class="grid">
        <div class="field"><label>{{ t('sign.bundleId') }}</label><input v-model="config.bundleId" spellcheck="false" /></div>
        <div class="field"><label>{{ t('sign.name') }}</label><input v-model="config.bundleName" /></div>
        <div class="field"><label>{{ t('sign.version') }}</label><input v-model="config.bundleVersion" /></div>
        <div class="field"><label>{{ t('sign.minVersion') }}</label><input v-model="config.minVersion" placeholder="14.0" /></div>
      </div>

      <div class="options">
        <label><input v-model="config.removeExtensions" type="checkbox" /> {{ t('sign.removeExtensions') }}</label>
        <label><input v-model="config.removeWatch" type="checkbox" /> {{ t('sign.removeWatch') }}</label>
        <label><input v-model="config.enableDocs" type="checkbox" /> {{ t('sign.enableDocs') }}</label>
        <label><input v-model="config.force" type="checkbox" /> --force</label>
      </div>

      <div class="row actions">
        <button class="primary" :disabled="busy" @click="start">{{ t('sign.start') }}</button>
        <button :disabled="!activeJob" @click="cancel">{{ t('common.cancel') }}</button>
        <span v-if="error" class="error">{{ error }}</span>
      </div>

      <div v-if="activeJob" class="progress"><div :style="{ width: `${activeJob.percent}%` }"></div></div>
      <div v-if="inspectResult" class="inspect">
        <strong>{{ inspectResult.name }}</strong>
        <span>{{ inspectResult.bundleId }} · {{ inspectResult.version }} · iOS {{ inspectResult.minVersion }}</span>
      </div>
    </section>
    <JobLog />
  </div>
</template>

