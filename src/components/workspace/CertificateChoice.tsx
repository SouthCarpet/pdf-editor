// Plan 177 A5 part C, controller calls 33 to 36: the list of certificates of
// the app, with the reason beside each one that cannot sign. The names are
// texts from the certificates: the list says so, and it judges nobody.
import { useTranslation } from "react-i18next";
import type { CertificateDate, CertificateInfo, CertificateProblem } from "@/bindings";
import { Button } from "@/components/ui/button";
import type { CertificateChoiceState } from "@/hooks/useCertificateChoice";
import { currentLocale } from "@/i18n/format";
import { saveErrorText } from "@/lib/saveError";
import { Choice, Failure } from "./copyDialogParts";

interface Props {
  choice: CertificateChoiceState;
  disabled: boolean;
}

export function CertificateChoice({ choice, disabled }: Props) {
  const { t } = useTranslation("workspace");
  const { list, readAgain, chosen } = choice;
  if (list.step === "reading") {
    return (
      <p role="status" className="k-caption">
        {t("certificate.reading")}
      </p>
    );
  }
  const again = (place: string) => (
    <Button variant="outline" size="sm" className={place} disabled={disabled} onClick={readAgain}>
      {t("certificate.read_again")}
    </Button>
  );
  if (list.step === "failed") {
    return (
      <>
        <Failure text={saveErrorText(list.error)} />
        {again("justify-self-start")}
      </>
    );
  }
  if (list.certificates.length === 0) {
    return (
      <>
        <p className="text-sm text-pretty">{t("certificate.none")}</p>
        {again("justify-self-start")}
      </>
    );
  }
  return (
    <>
      <div className="relative">
        {again("absolute -top-1 right-0")}
        <fieldset className="k-field-block" disabled={disabled}>
          <legend className="pb-2 text-sm font-semibold">{t("certificate.label")}</legend>
          <div className="-mx-1 max-h-[min(18rem,32vh)] overflow-y-auto px-1">
            {list.certificates.map((certificate) => (
              <CertificateRow
                key={certificate.hash}
                certificate={certificate}
                isChosen={certificate.hash === chosen?.hash}
                onChoose={() => choice.choose(certificate.hash)}
              />
            ))}
          </div>
          <p className="k-caption pt-1">{t("certificate.names_note")}</p>
        </fieldset>
      </div>
      {chosen !== null && chosen.date !== "valid" && (
        <DateNotice choice={choice} certificate={chosen} disabled={disabled} />
      )}
    </>
  );
}

const PROBLEMS: Record<CertificateProblem, { labelKey: string }> = {
  key_kind: { labelKey: "certificate.problem_key_kind" },
  form: { labelKey: "certificate.problem_form" },
  key_usage: { labelKey: "certificate.problem_key_usage" },
};

interface RowProps {
  certificate: CertificateInfo;
  isChosen: boolean;
  onChoose: () => void;
}

/** `bdi` keeps a name that runs from right to left inside its own line. The
 * reason takes the place of the date: one line less, and it is what counts. */
function CertificateRow({ certificate, isChosen, onChoose }: RowProps) {
  const { t } = useTranslation("workspace");
  const { name, issuer, problem } = certificate;
  return (
    <label className="k-radio-row grid w-full grid-cols-[18px_minmax(0,1fr)] items-start py-1">
      <input
        type="radio"
        name="certificate"
        className="k-radio-input mt-px"
        checked={isChosen}
        disabled={problem !== null}
        onChange={onChoose}
      />
      <span className="k-radio-dot mt-1.5 self-start" aria-hidden="true" />
      <span className="k-radio-text grid wrap-anywhere">
        <span>
          <bdi>{name || t("certificate.no_name")}</bdi>
        </span>
        <span className="k-caption">
          <bdi>{t("certificate.issued_by", { issuer: issuer || t("certificate.no_name") })}</bdi>
        </span>
        <span className="k-caption">
          {problem === null ? dateText(certificate, t) : t(PROBLEMS[problem].labelKey)}
        </span>
      </span>
    </label>
  );
}

const DATES: Record<CertificateDate, { labelKey: string }> = {
  valid: { labelKey: "certificate.ends" },
  over: { labelKey: "certificate.ended" },
  not_yet_valid: { labelKey: "certificate.starts" },
};

type Translate = (key: string, values: Record<string, string>) => string;

function dateText(certificate: CertificateInfo, t: Translate): string {
  return t(DATES[certificate.date].labelKey, { date: dayOf(certificate) });
}

/** The day that decides: the first one of a certificate that is not valid yet,
 * the last one of each other certificate. */
function dayOf({ date, starts_at_ms, ends_at_ms }: CertificateInfo): string {
  const format = new Intl.DateTimeFormat(currentLocale(), { dateStyle: "long" });
  return format.format(date === "not_yet_valid" ? starts_at_ms : ends_at_ms);
}

/** Controller call 36: the user reads this before the signature. */
function DateNotice({
  choice,
  certificate,
  disabled,
}: {
  choice: CertificateChoiceState;
  certificate: CertificateInfo;
  disabled: boolean;
}) {
  const { t } = useTranslation("workspace");
  const values = { date: dayOf(certificate) };
  return (
    <div className="grid gap-2">
      <div role="status" className="k-alert k-alert--warning text-sm">
        <span className="k-mark k-mark--half k-alert-icon" aria-hidden="true" />
        <p className="k-alert-body min-w-0 text-pretty">
          {certificate.date === "over"
            ? t("certificate.over_notice", values)
            : t("certificate.not_yet_notice", values)}
        </p>
      </div>
      <Choice checked={choice.dateIsFine} disabled={disabled} onChange={choice.setDateIsFine}>
        {t("certificate.date_confirm")}
      </Choice>
    </div>
  );
}
