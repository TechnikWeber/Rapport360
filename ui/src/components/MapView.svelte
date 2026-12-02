<script lang="ts">
  import { onMount } from 'svelte';
  import { geoPath, geoNaturalEarth1, geoAzimuthalEquidistant, geoAzimuthalEqualArea, geoGraticule10, geoCircle, geoDistance, geoContains } from 'd3-geo';
  import { feature, mesh } from 'topojson-client';
  import type { Topology, GeometryCollection } from 'topojson-specification';
  import type { Feature, FeatureCollection, Geometry, MultiLineString, MultiPolygon, Polygon } from 'geojson';
  import worldData from 'world-atlas/countries-110m.json';
  import { api } from '../lib/api';
  import { t, i18n } from '../lib/i18n.svelte';
  import { app } from '../lib/state.svelte';
  import { fmtDate, fmtDateTime, fmtKm } from '../lib/format';
  import type { MapData, MapPoint } from '../lib/types';

  // Offline basemap (Natural Earth via world-atlas, public domain) – no tile server needed.
  const world = worldData as unknown as Topology<{ countries: GeometryCollection; land: GeometryCollection }>;
  const land = feature(world, world.objects.land) as FeatureCollection | Feature;
  const borders = mesh(world, world.objects.countries, (a, b) => a !== b);
  const countries = (feature(world, world.objects.countries) as FeatureCollection).features;
  const graticule = geoGraticule10();
  // Europe as amateur radio sees it: Iceland to the Urals' foothills, North Cape to the Canaries.
  const EUROPE: Feature = {
    type: 'Feature',
    properties: {},
    geometry: { type: 'MultiPoint', coordinates: [[-24, 35], [40, 35], [40, 71], [-24, 71], [10, 72], [10, 34]] },
  };
  // ISO 3166 numeric → alpha-2 for the country button's name in the UI language.
  const ALPHA2: Record<string, string> = {
    '276': 'DE', '040': 'AT', '756': 'CH', '528': 'NL', '056': 'BE', '442': 'LU', '250': 'FR', '380': 'IT',
    '724': 'ES', '620': 'PT', '826': 'GB', '372': 'IE', '208': 'DK', '752': 'SE', '578': 'NO', '246': 'FI',
    '616': 'PL', '203': 'CZ', '703': 'SK', '348': 'HU', '705': 'SI', '191': 'HR', '840': 'US', '124': 'CA',
    '036': 'AU', '392': 'JP', '300': 'GR', '642': 'RO', '100': 'BG', '233': 'EE', '428': 'LV', '440': 'LT',
  };
  const EARTH_KM_PER_DEG = 111.195;

  const BAND_COLORS: Record<string, string> = {
    '160m': '#7b4ea3', '80m': '#4a5fc1', '60m': '#3c7fd6', '40m': '#1f9bd1', '30m': '#14a6a0',
    '20m': '#2a9d52', '17m': '#7aa828', '15m': '#c0a018', '12m': '#e08a16', '10m': '#e0602a',
    '6m': '#d63e5c', '2m': '#b8327c', '70cm': '#8f3aa1',
  };

  let data = $state<MapData | null>(null);
  let region = $state<'world' | 'europe' | 'country'>('world');
  let greatCircle = $state(false);
  $effect(() => {
    const p = app.pending;
    if (p?.kind !== 'map') return;
    app.pending = null;
    if (p.region === 'gc') {
      region = 'world';
      greatCircle = true;
    } else {
      region = p.region;
      greatCircle = false;
    }
  });
  // Finer coastlines and borders (1:50 million) for Europe and the country, loaded when needed.
  let detail = $state<{ land: FeatureCollection | Feature; borders: MultiLineString; countries: Feature[] } | null>(null);
  $effect(() => {
    if (region === 'world' || detail) return;
    import('world-atlas/countries-50m.json').then((m) => {
      const fine = m.default as unknown as Topology<{ countries: GeometryCollection; land: GeometryCollection }>;
      detail = {
        land: feature(fine, fine.objects.land) as FeatureCollection | Feature,
        borders: mesh(fine, fine.objects.countries, (a, b) => a !== b),
        countries: (feature(fine, fine.objects.countries) as FeatureCollection).features,
      };
    });
  });
  let layers = $state({ points: true, lines: true, labels: false, grid: false });
  let cutoff = $state(0);
  let playing = $state(false);
  let hovered = $state<MapPoint | null>(null);
  let frame = 0;

  onMount(() => {
    // `?region=europe|country` for screenshots
    const r = new URLSearchParams(location.search).get('region');
    if (r === 'europe' || r === 'country') region = r;
    api.mapData().then((d) => {
      data = d;
      cutoff = maxTime();
    });
    return () => cancelAnimationFrame(frame);
  });

  const points = $derived(
    [...(data?.points ?? [])]
      .map((p) => ({ ...p, distance_km: p.distance_km ?? (data?.home ? geoDistance([data.home.lon, data.home.lat], [p.lon, p.lat]) * 6371.0088 : null) }))
      .sort((a, b) => a.start.localeCompare(b.start)),
  );
  const minTime = () => (points.length ? Date.parse(points[0].start) : 0);
  const maxTime = () => (points.length ? Date.parse(points[points.length - 1].start) : 0);
  const visible = $derived(points.filter((p) => Date.parse(p.start) <= cutoff));
  const farthest = $derived([...visible].filter((p) => p.distance_km != null).sort((a, b) => b.distance_km! - a.distance_km!).slice(0, 5));

  const W = 960;
  const azimuthal = $derived(region === 'world' && greatCircle && !!data?.home);
  const H = $derived(region !== 'world' ? 720 : azimuthal ? 900 : 500);

  // The country (the part of it) the station is in, for the country view.
  const homeCountry = $derived.by(() => {
    const home = data?.home;
    if (!home) return null;
    const pt: [number, number] = [home.lon, home.lat];
    const c = (detail?.countries ?? countries).find((f) => geoContains(f, pt));
    if (!c) return null;
    let shape: Feature = c;
    if (c.geometry.type === 'MultiPolygon') {
      // Only the polygon with the station: mainland France, not French Guiana.
      const poly = (c.geometry as MultiPolygon).coordinates.find((p) =>
        geoContains({ type: 'Polygon', coordinates: p } as Polygon, pt),
      );
      if (poly) shape = { type: 'Feature', properties: {}, geometry: { type: 'Polygon', coordinates: poly } };
    }
    const code = ALPHA2[String(c.id)];
    let name = (c.properties as { name?: string } | null)?.name ?? '';
    if (code) {
      try {
        name = new Intl.DisplayNames([i18n.lang], { type: 'region' }).of(code) ?? name;
      } catch {
        /* keep the English name */
      }
    }
    return { shape, name };
  });

  const projection = $derived.by(() => {
    const home = data?.home;
    if (azimuthal && home) {
      return geoAzimuthalEquidistant()
        .rotate([-home.lon, -home.lat])
        .clipAngle(179.9)
        .fitExtent([[10, 10], [W - 10, H - 10]], { type: 'Sphere' });
    }
    if (region !== 'world') {
      const target = region === 'country' && homeCountry ? homeCountry.shape : EUROPE;
      const [lon, lat] = region === 'europe' ? [12, 54] : centroidOf(target);
      return geoAzimuthalEqualArea()
        .rotate([-lon, -lat])
        .fitExtent([[24, 24], [W - 24, H - 24]], target)
        .clipExtent([[0, 0], [W, H]]);
    }
    return geoNaturalEarth1().fitExtent([[10, 10], [W - 10, H - 10]], { type: 'Sphere' });
  });

  function centroidOf(f: Feature): [number, number] {
    const pts: number[][] = [];
    const g = f.geometry as Polygon;
    for (const ring of g.coordinates ?? []) pts.push(...ring);
    if (!pts.length) return [10, 51];
    const lon = pts.reduce((a, p) => a + p[0], 0) / pts.length;
    const lat = pts.reduce((a, p) => a + p[1], 0) / pts.length;
    return [lon, lat];
  }
  const path = $derived(geoPath(projection));

  const rings = $derived.by(() => {
    const home = data?.home;
    if (!azimuthal || !home) return [];
    return [2500, 5000, 10000, 15000].map((km) => ({
      km,
      d: path(geoCircle().center([home.lon, home.lat]).radius(km / EARTH_KM_PER_DEG)()) ?? '',
    }));
  });

  // Maidenhead fields: 20° × 10°, drawn with many points so they bend with the projection.
  const gridLines: MultiLineString = (() => {
    const lines: [number, number][][] = [];
    for (let lon = -180; lon <= 180; lon += 20) lines.push(Array.from({ length: 37 }, (_, i) => [lon, -90 + i * 5]));
    for (let lat = -80; lat <= 80; lat += 10) lines.push(Array.from({ length: 73 }, (_, i) => [-180 + i * 5, lat]));
    return { type: 'MultiLineString', coordinates: lines };
  })();
  const gridLabels = (() => {
    const out: { name: string; lon: number; lat: number }[] = [];
    for (let x = 0; x < 18; x++)
      for (let y = 0; y < 18; y++)
        out.push({ name: String.fromCharCode(65 + x) + String.fromCharCode(65 + y), lon: -170 + x * 20, lat: -85 + y * 10 });
    return out;
  })();

  function project(lon: number, lat: number): [number, number] | null {
    return projection([lon, lat]) ?? null;
  }

  function line(p: MapPoint): string {
    const home = data?.home;
    if (!home) return '';
    return path({ type: 'LineString', coordinates: [[home.lon, home.lat], [p.lon, p.lat]] } as Geometry) ?? '';
  }

  function color(p: MapPoint) {
    return BAND_COLORS[p.band ?? ''] ?? 'var(--accent)';
  }

  function togglePlay() {
    if (playing) {
      playing = false;
      cancelAnimationFrame(frame);
      return;
    }
    playing = true;
    const start = minTime();
    const end = maxTime();
    if (cutoff >= end) cutoff = start;
    const duration = 10_000;
    const t0 = performance.now() - ((cutoff - start) / Math.max(1, end - start)) * duration;
    const step = (now: number) => {
      const f = Math.min(1, (now - t0) / duration);
      cutoff = start + f * (end - start);
      if (f < 1 && playing) frame = requestAnimationFrame(step);
      else playing = false;
    };
    frame = requestAnimationFrame(step);
  }

  const summary = $derived(
    t('map.count', { n: visible.length, total: points.length }) +
      (farthest[0] ? ` · ${t('map.farthest', { call: farthest[0].call, km: fmtKm(farthest[0].distance_km) })}` : ''),
  );
</script>

<section class="map-screen" aria-labelledby="map-title">
  <div class="head">
    <h1 id="map-title">{t('map.title')}</h1>
    <div class="controls">
      <div class="view">
        <div class="toggle-group" role="group" aria-label={t('map.projection')}>
          <button aria-pressed={region === 'world'} onclick={() => (region = 'world')}>{t('map.proj.world')}</button>
          <button aria-pressed={region === 'europe'} onclick={() => (region = 'europe')}>{t('map.region.europe')}</button>
          {#if homeCountry}
            <button aria-pressed={region === 'country'} onclick={() => (region = 'country')}>{homeCountry.name}</button>
          {/if}
        </div>
        <button
          class="gc-toggle"
          aria-pressed={azimuthal}
          disabled={!data?.home}
          onclick={() => {
            greatCircle = !azimuthal;
            region = 'world';
          }}
          title={t('map.proj.azimuthal.hint')}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9" /><circle cx="12" cy="12" r="5" /><circle cx="12" cy="12" r="1.2" /></svg>
          {t('map.proj.azimuthal')}
        </button>
      </div>
      <span class="sep" aria-hidden="true"></span>
      <span class="layers-label">{t('map.show')}</span>
      <div class="toggle-group" role="group" aria-label={t('map.layers')}>
        <button aria-pressed={layers.points} onclick={() => (layers.points = !layers.points)}>{t('map.layer.points')}</button>
        <button aria-pressed={layers.lines} onclick={() => (layers.lines = !layers.lines)}>{t('map.layer.lines')}</button>
        <button aria-pressed={layers.labels} onclick={() => (layers.labels = !layers.labels)}>{t('map.layer.labels')}</button>
        <button aria-pressed={layers.grid} onclick={() => (layers.grid = !layers.grid)}>{t('map.layer.grid')}</button>
      </div>
    </div>
  </div>

  {#if data && !data.home}<p class="note">{t('map.no_home')}</p>{/if}

  <div class="card frame">
    <svg class="map" viewBox={`0 0 ${W} ${H}`} role="img" aria-label={`${t('map.title')}: ${summary}`}>
      <path class="sphere" d={path({ type: 'Sphere' }) ?? ''} />
      <path class="graticule" d={path(graticule) ?? ''} />
      <path class="land" d={path(region !== 'world' && detail ? detail.land : land) ?? ''} />
      {#if region === 'country' && homeCountry}<path class="own-country" d={path(homeCountry.shape) ?? ''} />{/if}
      <path class="borders" d={path(region !== 'world' && detail ? detail.borders : borders) ?? ''} />
      {#if layers.grid}
        <path class="grid" d={path(gridLines) ?? ''} />
        {#each gridLabels as g (g.name)}
          {@const xy = project(g.lon, g.lat)}
          {#if xy}<text class="grid-label" x={xy[0]} y={xy[1]}>{g.name}</text>{/if}
        {/each}
      {/if}
      {#each rings as r (r.km)}
        <path class="ring" d={r.d} />
      {/each}
      {#if layers.lines}
        {#each visible as p (p.id)}
          <path class="gc" d={line(p)} stroke={color(p)} />
        {/each}
      {/if}
      {#if layers.points}
        {#each visible as p (p.id)}
          {@const xy = project(p.lon, p.lat)}
          {#if xy}
            <circle
              cx={xy[0]}
              cy={xy[1]}
              r={hovered?.id === p.id ? 6 : 3.6}
              fill={color(p)}
              role="presentation"
              onpointerenter={() => (hovered = p)}
              onpointerleave={() => (hovered = null)}
            >
              <title>{p.call} · {fmtDate(p.start)} · {p.band ?? ''} {p.mode}{p.distance_km ? ` · ${fmtKm(p.distance_km)}` : ''}</title>
            </circle>
            {#if layers.labels && p.distance_km}
              <text class="km" x={xy[0] + 6} y={xy[1] - 6}>{p.call} {fmtKm(p.distance_km)}</text>
            {/if}
          {/if}
        {/each}
      {/if}
      {#if data?.home}
        {@const h = project(data.home.lon, data.home.lat)}
        {#if h}<circle class="home" cx={h[0]} cy={h[1]} r="6" />{/if}
      {/if}
    </svg>
    <p class="info" aria-live="polite">
      {#if hovered}
        <strong class="mono">{hovered.call}</strong> · {fmtDateTime(hovered.start)} · {hovered.band ?? ''} {hovered.mode}{hovered.distance_km ? ` · ${fmtKm(hovered.distance_km)}` : ''}
      {:else}
        {summary}
      {/if}
    </p>
  </div>

  {#if points.length > 1 && maxTime() > minTime()}
    <div class="timeline card">
      <button class="btn" onclick={togglePlay} aria-pressed={playing}>{playing ? t('map.pause') : t('map.play')}</button>
      <label class="slider">
        <span class="sr-only">{t('map.timeline')}</span>
        <input type="range" min={minTime()} max={maxTime()} step="60000" bind:value={cutoff} aria-valuetext={t('map.until', { date: fmtDate(new Date(cutoff).toISOString()) })} />
      </label>
      <span class="mono until">{t('map.until', { date: fmtDate(new Date(cutoff || Date.now()).toISOString()) })}</span>
    </div>
  {:else if data && points.length === 0}
    <p class="note">{t('map.empty')}</p>
  {/if}

  {#if farthest.length}
    <ol class="farthest" aria-label={t('map.layer.labels')}>
      {#each farthest as p (p.id)}
        <li><span class="mono">{p.call}</span> <span class="muted">{fmtKm(p.distance_km)} · {fmtDate(p.start)} · {p.band}</span></li>
      {/each}
    </ol>
  {/if}
</section>

<style>
  .map-screen {
    display: grid;
    gap: 0.75rem;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    align-items: center;
    justify-content: space-between;
  }
  h1 {
    font-size: 1.3rem;
  }
  .controls {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem 0.75rem;
    align-items: center;
  }
  .view {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
  }
  .gc-toggle {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    border: 1px solid var(--border);
    background: var(--surface);
    border-radius: 999px;
    padding: 0.35rem 0.8rem;
    cursor: pointer;
    font-size: 0.85rem;
    min-height: 2.2rem;
  }
  .gc-toggle svg {
    width: 1rem;
    height: 1rem;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
  }
  .gc-toggle[aria-pressed='true'] {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent, #fff);
  }
  .gc-toggle:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .sep {
    width: 1px;
    align-self: stretch;
    background: var(--border);
    margin: 0 0.25rem;
  }
  .layers-label {
    font-size: 0.8rem;
    color: var(--text-muted);
  }
  .controls button {
    font-family: var(--font-ui);
  }
  .frame {
    padding: 0.5rem;
    overflow: hidden;
  }
  svg.map {
    width: 100%;
    height: auto;
    display: block;
    /* the whole screen fits the window: header, controls and timeline included */
    max-height: max(16rem, calc(100dvh - 22rem));
  }
  .own-country {
    fill: color-mix(in srgb, var(--accent) 10%, transparent);
    stroke: none;
  }
  .sphere {
    fill: color-mix(in srgb, var(--accent-soft) 45%, var(--surface));
    stroke: var(--border);
  }
  .graticule {
    fill: none;
    stroke: var(--border);
    stroke-width: 0.4;
    opacity: 0.6;
  }
  .land {
    fill: var(--surface-2);
    stroke: none;
  }
  .borders {
    fill: none;
    stroke: var(--border);
    stroke-width: 0.5;
  }
  .grid {
    fill: none;
    stroke: var(--warm);
    stroke-width: 0.6;
    opacity: 0.55;
  }
  .grid-label {
    font: 600 9px var(--font-mono);
    fill: var(--warm);
    opacity: 0.7;
    text-anchor: middle;
  }
  .ring {
    fill: none;
    stroke: var(--accent);
    stroke-dasharray: 4 4;
    stroke-width: 0.8;
    opacity: 0.6;
  }
  .gc {
    fill: none;
    stroke-width: 1;
    opacity: 0.45;
  }
  svg.map circle {
    stroke: var(--surface);
    stroke-width: 1;
    cursor: pointer;
  }
  .home {
    fill: var(--warm);
    stroke: var(--text);
    stroke-width: 1.5;
  }
  .km {
    font: 10px var(--font-mono);
    fill: var(--text);
    paint-order: stroke;
    stroke: var(--surface);
    stroke-width: 3px;
  }
  .info {
    margin: 0.4rem 0.4rem 0.2rem;
    font-size: 0.85rem;
    min-height: 1.3rem;
  }
  .timeline {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 0.6rem 0.8rem;
  }
  .slider {
    flex: 1;
  }
  .slider input {
    width: 100%;
    accent-color: var(--accent);
  }
  .until {
    font-size: 0.85rem;
    white-space: nowrap;
  }
  .note {
    margin: 0;
    padding: 0.6rem 0.8rem;
    border-radius: var(--radius-sm);
    background: var(--warm-soft);
  }
  .farthest {
    margin: 0;
    padding-left: 1.4rem;
    display: grid;
    gap: 0.2rem;
    font-size: 0.88rem;
  }
</style>
