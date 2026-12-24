<script setup>
import { APPLE_SVG, FLATPAK_SVG, LINUX_SVG, TRUENAS_SVG, UNRAID_SVG, WINDOWS_SVG, ZIP_SVG } from '@glimstone/core/appMarks';
import { Card } from '@glimstone/vue';
import Build from '../parts/Build.vue';
import DockerBuild from '../parts/DockerBuild.vue';
import { t } from '../text.js';
import { REPO, VERSION, desktop } from '../updates.js';

const FILES = `${REPO}/releases/latest/download/desktop-goose-unleashed-`;
const perChip = (name, x64, arm) => [
  { name, sub: 'x64', href: FILES + x64 },
  { name: 'ARM64', label: `${name} ARM64`, href: FILES + arm },
];
</script>

<!-- Shows the form of the app this one is not. -->
<template>
  <Card v-if="desktop" :title="t().serverApp" :hint="t().serverAppHint">
    <div class="glim-readme-btn-rows">
      <Build brand="unraid" :svg="UNRAID_SVG" :parts="[{ name: 'Unraid' }]" />
      <Build brand="truenas" :svg="TRUENAS_SVG" :parts="[{ name: 'TrueNAS' }]" />
      <DockerBuild />
      <Build brand="zip" :svg="ZIP_SVG" :parts="[{ name: t().source, sub: 'ZIP', href: `${REPO}/archive/refs/tags/v${VERSION}.zip` }]" />
    </div>
  </Card>
  <Card v-else :title="t().desktopApp" :hint="t().desktopAppHint">
    <div class="glim-readme-btn-rows">
      <Build brand="windows" :svg="WINDOWS_SVG" :parts="perChip('Windows', 'windows-amd64-installer.exe', 'windows-arm64-installer.exe')" />
      <Build brand="apple" :svg="APPLE_SVG" :parts="[{ name: 'macOS', sub: 'Apple & Intel', href: `${FILES}macos-universal.dmg` }]" />
      <Build brand="linux" :svg="LINUX_SVG" :parts="perChip('AppImage', 'linux-amd64.AppImage', 'linux-arm64.AppImage')" />
      <Build brand="linux" :svg="LINUX_SVG" :parts="perChip('Debian', 'linux-amd64.deb', 'linux-arm64.deb')" />
      <Build brand="flatpak" :svg="FLATPAK_SVG" :parts="perChip('Flatpak', 'linux-amd64.flatpak', 'linux-arm64.flatpak')" />
    </div>
  </Card>
</template>
