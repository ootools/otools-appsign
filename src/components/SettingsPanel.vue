<script setup lang="ts">
import { ref, watch } from 'vue';
import { t } from '../i18n.ts';
import { client, settings, refresh } from '../store.ts';

const anisetteUrl = ref(settings.value.anisetteUrl);
const message = ref('');

watch(settings, (value) => {
  anisetteUrl.value = value.anisetteUrl;
});

async function save(): Promise<void> {
  try {
    await client.value?.setAnisetteUrl(anisetteUrl.value.trim());
    message.value = t('common.ok');
    await refresh();
  } catch (cause) {
    message.value = cause instanceof Error ? cause.message : String(cause);
  }
}
</script>

<template>
  <section class="panel">
    <div class="panel-head"><h2>{{ t('settings.title') }}</h2></div>
    <div class="field">
      <label>{{ t('settings.anisette') }}</label>
      <div class="row">
        <input v-model="anisetteUrl" spellcheck="false" />
        <button size="small" @click="save">{{ t('common.ok') }}</button>
      </div>
      <small class="muted">{{ t('settings.hint') }}</small>
    </div>
    <div class="field"><label>{{ t('settings.zsign') }}</label><span>{{ settings.zsignAvailable ? 'zsign' : '—' }}</span></div>
    <div class="field"><label>{{ t('settings.about') }}</label><span>otools-appsign · GPL-3.0-or-later</span></div>
    <p v-if="message" class="notice">{{ message }}</p>
  </section>
</template>
