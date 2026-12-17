// Clears the previous run's coverage so the gate judges this run only.
import fs from 'node:fs';
import { COVERAGE_DIR } from './fixtures.mjs';

export default function setup() {
  fs.rmSync(COVERAGE_DIR, { recursive: true, force: true });
}
