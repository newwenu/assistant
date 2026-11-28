#!/usr/bin/env node
// 特性清单派生：`config/features.json` 是唯一真源，
// `vite.config.ts` 与 `vitest.config.ts` 共用本模块，避免出现第二份派生规则。

import fs from "node:fs";
import process from "node:process";

/**
 * @typedef {object} FeatureSpec
 * @property {boolean} default
 * @property {string} [cargoFeature]
 * @property {string} [env]
 */

/**
 * @typedef {object} FeatureEntry
 * @property {string} id
 * @property {FeatureSpec} spec
 */

/** @typedef {Record<string, string | undefined>} FeatureEnv */

const FEATURE_ID_PATTERN = /^[a-z][a-z0-9_]*$/;
const FEATURE_KEYS = ["default", "cargoFeature", "env"];

/**
 * @param {string} id
 * @returns {string}
 */
export function featureEnv(id) {
  return `${id.toUpperCase()}_ENABLED`;
}

/**
 * @param {string} manifestPath
 * @returns {FeatureEntry[]}
 */
export function loadFeatureManifest(manifestPath) {
  /** @type {Record<string, FeatureSpec>} */
  const manifest = JSON.parse(fs.readFileSync(manifestPath, "utf8"));
  const entries = Object.entries(manifest);
  if (entries.length === 0) {
    throw new Error("config/features.json 未声明任何特性");
  }
  for (const [id, spec] of entries) {
    if (!FEATURE_ID_PATTERN.test(id)) {
      throw new Error(`特性 id '${id}' 必须匹配 ${FEATURE_ID_PATTERN.source}`);
    }
    for (const key of Object.keys(spec)) {
      if (!FEATURE_KEYS.includes(key)) {
        throw new Error(`特性 '${id}' 含未知键 '${key}'`);
      }
    }
    if (typeof spec.default !== "boolean") {
      throw new Error(`特性 '${id}' 的 default 必须是布尔值`);
    }
    if (spec.cargoFeature !== undefined && spec.cargoFeature !== id) {
      throw new Error(`特性 '${id}' 的 cargoFeature 必须等于 id`);
    }
    if (spec.env !== undefined && spec.env !== featureEnv(id)) {
      throw new Error(`特性 '${id}' 的 env 必须等于 ${featureEnv(id)}`);
    }
  }
  return entries.map(([id, spec]) => ({ id, spec }));
}

/**
 * @param {string} id
 * @param {FeatureSpec} spec
 * @param {FeatureEnv} [env]
 * @returns {boolean}
 */
export function featureEnabled(id, spec, env = process.env) {
  const override = env[featureEnv(id)];
  return override === undefined ? spec.default : override !== "0";
}

/**
 * @param {FeatureEntry[]} entries
 * @param {FeatureEnv} [env]
 * @returns {Record<string, string>}
 */
export function featureDefines(entries, env = process.env) {
  /** @type {Record<string, string>} */
  const defines = {};
  for (const { id, spec } of entries) {
    defines[`__${featureEnv(id)}__`] = JSON.stringify(
      featureEnabled(id, spec, env),
    );
  }
  return defines;
}

/**
 * @param {FeatureEntry[]} entries
 * @param {FeatureEnv} [env]
 * @returns {string[]}
 */
export function disabledFeatureIds(entries, env = process.env) {
  return entries
    .filter(({ id, spec }) => !featureEnabled(id, spec, env))
    .map(({ id }) => id);
}

const PRESET_KEYS = ["features"];

/**
 * 预置一致性判定（纯函数，便于用构造输入做负向自测）。
 *
 * @param {FeatureEntry[]} entries
 * @param {unknown} presets
 * @returns {string[]}
 */
export function presetProblems(entries, presets) {
  /** @type {string[]} */
  const problems = [];
  if (
    presets === null ||
    typeof presets !== "object" ||
    Array.isArray(presets)
  ) {
    return ["预置表必须是对象"];
  }
  /** @type {Record<string, unknown>} */
  const table = presets;
  const names = Object.keys(table);
  if (names.length === 0) {
    return ["预置表为空（空表等于断言失效）"];
  }
  const known = entries.map(({ id }) => id);
  const knownSorted = [...known].sort().join(",");
  /** @type {Set<string>} */
  const singleFeaturePresets = new Set();

  for (const name of names) {
    const preset = table[name];
    if (
      preset === null ||
      typeof preset !== "object" ||
      Array.isArray(preset)
    ) {
      problems.push(`预置 '${name}' 必须是对象`);
      continue;
    }
    for (const key of Object.keys(preset)) {
      if (!PRESET_KEYS.includes(key)) {
        problems.push(`预置 '${name}' 含未知键 '${key}'，只允许 features`);
      }
    }
    if (!Object.hasOwn(preset, "features")) {
      problems.push(`预置 '${name}' 缺少 features 字段`);
      continue;
    }
    const features = /** @type {Record<string, unknown>} */ (preset).features;
    if (
      !Array.isArray(features) ||
      features.some((id) => typeof id !== "string")
    ) {
      problems.push(`预置 '${name}' 的 features 必须是字符串数组`);
      continue;
    }
    /** @type {string[]} */
    const ids = features;
    if (new Set(ids).size !== ids.length) {
      problems.push(`预置 '${name}' 含重复特性`);
    }
    for (const id of ids) {
      if (!known.includes(id)) {
        problems.push(
          `预置 '${name}' 含未知特性 '${id}'，可用值：${known.join(", ")}`,
        );
      }
    }
    if (name === "full" && [...ids].sort().join(",") !== knownSorted) {
      problems.push(`预置 full 必须等于清单全集 [${knownSorted}]`);
    }
    if (name === "slim" && ids.length > 0) {
      problems.push("预置 slim 必须为空集合");
    }
    if (ids.length === 1 && known.includes(ids[0])) {
      singleFeaturePresets.add(ids[0]);
    }
  }

  for (const name of ["full", "slim"]) {
    if (!names.includes(name)) {
      problems.push(`缺少隐式两态预置 '${name}'`);
    }
  }
  for (const id of known) {
    if (!singleFeaturePresets.has(id)) {
      problems.push(
        `特性 '${id}' 没有单特性预置（features 恰为该 id 的一条），变体无法逐个枚举`,
      );
    }
  }
  return problems;
}

/**
 * 读 `config/presets.json` 并判定；与 `scripts/feature-build.ps1` 的
 * `Get-PresetFeatures` 同口径，但返回问题清单而不是抛首个错误。
 *
 * @param {FeatureEntry[]} entries
 * @param {string} presetsPath
 * @returns {string[]}
 */
export function featurePresetProblems(entries, presetsPath) {
  /** @type {unknown} */
  let presets;
  try {
    presets = JSON.parse(fs.readFileSync(presetsPath, "utf8"));
  } catch (error) {
    return [`${presetsPath} 不可解析：${error.message}`];
  }
  return presetProblems(entries, presets);
}
