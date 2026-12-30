#!/usr/bin/env bash
# Stage 50 golden update helper. CI never auto-blesses; explicit approval is
# required in the environment and recorded in the approval commit message.
set -euo pipefail
if [[ "${GOLDEN_APPROVED:-}" != "1" ]]; then
  echo "Refusing to update goldens: set GOLDEN_APPROVED=1 after human review." >&2
  echo "به‌روزرسانی طلایی‌ها رد شد: بعد از بازبینی انسانی GOLDEN_APPROVED=1 را تنظیم کن." >&2
  exit 2
fi
if [[ -z "${GOLDEN_APPROVER:-}" ]]; then
  echo "Set GOLDEN_APPROVER to the approving person's name." >&2
  exit 2
fi
echo "Golden update approved by ${GOLDEN_APPROVER}; run scripts/capture-stage50.mjs / bless tool and commit with 'Golden-Approved: ${GOLDEN_APPROVER}'."
echo "به‌روزرسانی طلایی با تأیید ${GOLDEN_APPROVER} ثبت می‌شود؛ کامیت را با برچسب Golden-Approved بفرست."
