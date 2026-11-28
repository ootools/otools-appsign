<script setup lang="ts">
import { computed, ref } from 'vue';
import { t } from '../i18n.ts';
import { adapter, certs, client, trackJob, refresh } from '../store.ts';
import type { BaseProject } from '../types.ts';
import { displayName, formatSize, isCustomBase, kindLabelKey } from '../domain/hbuilderx.ts';
import JobLog from './JobLog.vue';

const root = ref('');
const projects = ref<BaseProject[]>([]);
const selected = ref('');
const scanned = ref(false);
const identityMode = ref<'certificate' | 'adhoc'>('certificate');
const certId = ref('');
const outputMode = ref<'beside' | 'inplace'>('beside');
const busy = ref(false);
const error = ref('');
const message = ref('');

const chosen = computed(() => projects.value.find((item) => item.ipa_path === selected.value) ?? null);
const signable = computed(() => projects.value.filter(isCustomBase));

async function pickRoot(): Promise<void> {
  const path = await adapter.value?.pickDirectory();
  if (path) root.value = path;
}

async function scan(): Promise<void> {
  if (!root.value || !client.value) return;
  busy.value = true;
  error.value = '';
  try {
    const result = await client.value.hbuilderxProjects(root.value);
    projects.value = result.projects;
    scanned.value = true;
    selected.value = signable.value[0]?.ipa_path ?? '';
    message.value = `${result.projects.length} ${t('hbx.found')}`;
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    busy.value = false;
  }
}

async function oneClick(): Promise<void> {
  const project = chosen.value;
  if (!project || !client.value) return;
  if (identityMode.value === 'certificate' && !certId.value) {
    error.value = t('sign.noCert');
    return;
  }
  if (outputMode.value === 'inplace' && !window.confirm(t('hbx.inplaceConfirm'))) return;
  busy.value = true;
  error.value = '';
  try {
    const result = await client.value.hbuilderxOneClick({
      ipa_path: project.ipa_path,
      identity_mode: identityMode.value,
      cert_id: identityMode.value === 'certificate' ? certId.value : undefined,
      output_mode: outputMode.value,
    });
    trackJob(result.jobId);
    message.value = `${t('hbx.started')} ${result.outputPath}`;
    await refresh();
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="panel-stack">
    <section class="panel">
      <div class="panel-head"><h2>{{ t('hbx.title') }}</h2><span class="notice">{{ t('hbx.hint') }}</span></div>

      <div class="field">
        <label>{{ t('hbx.root') }}</label>
        <div class="row">
          <input v-model="root" :placeholder="t('hbx.rootPlaceholder')" spellcheck="false" />
          <button size="small" @click="pickRoot">{{ t('sign.browse') }}</button>
          <button class="primary" :disabled="busy || !root" @click="scan">{{ t('hbx.scan') }}</button>
        </div>
      </div>

      <p v-if="scanned && !projects.length" class="muted">{{ t('hbx.empty') }}</p>
      <ul v-else class="card-list">
        <li v-for="project in projects" :key="project.ipa_path" class="card" :class="{ selected: selected === project.ipa_path, disabled: !isCustomBase(project) }" @click="isCustomBase(project) && (selected = project.ipa_path)">
          <div class="card-main">
            <strong>{{ displayName(project) }}</strong>
            <span class="muted">{{ project.app_id || '—' }} · {{ project.ipa_name }} · {{ formatSize(project.size) }}</span>
            <span class="muted">{{ project.project_path }}</span>
          </div>
          <span class="badge" :class="{ warn: project.kind === 'standard_copy' }">{{ t(kindLabelKey(project.kind)) }}</span>
        </li>
      </ul>

      <div class="one-click">
        <div class="field">
          <label>{{ t('sign.identity') }}</label>
          <div class="row segmented">
            <label><input v-model="identityMode" type="radio" value="certificate" /> {{ t('sign.certMode') }}</label>
            <label><input v-model="identityMode" type="radio" value="adhoc" /> {{ t('sign.adhocMode') }}</label>
          </div>
        </div>
        <div v-if="identityMode === 'certificate'" class="field">
          <label>{{ t('sign.cert') }}</label>
          <select v-model="certId">
            <option value="">{{ t('sign.noCert') }}</option>
            <option v-for="cert in certs" :key="cert.id" :value="cert.id">{{ cert.label || cert.subject || cert.id }}</option>
          </select>
        </div>
        <div class="field">
          <label>{{ t('hbx.output') }}</label>
          <div class="row segmented">
            <label><input v-model="outputMode" type="radio" value="beside" /> {{ t('hbx.beside') }}</label>
            <label><input v-model="outputMode" type="radio" value="inplace" /> {{ t('hbx.inplace') }}</label>
          </div>
          <small class="muted">{{ t('hbx.inplaceHint') }}</small>
        </div>
        <button class="primary" :disabled="busy || !chosen" @click="oneClick">{{ t('hbx.oneClick') }}</button>
      </div>

      <p v-if="message" class="notice">{{ message }}</p>
      <p v-if="error" class="error">{{ error }}</p>
    </section>
    <JobLog />
  </div>
</template>
