import type { Feature } from "../features/registry";

interface Props {
  features: Feature[];
  activeId: string;
  onSelect: (id: string) => void;
}

/** Left rail built from the feature registry. */
export function FeatureNav({ features, activeId, onSelect }: Props) {
  const item = (f: Feature) => {
    const Icon = f.Icon;
    const active = f.id === activeId;
    return (
      <button
        key={f.id}
        type="button"
        className={active ? "active" : ""}
        aria-current={active ? "page" : undefined}
        onClick={() => onSelect(f.id)}
      >
        <Icon />
        {f.navLabel ?? f.label}
      </button>
    );
  };

  return (
    <nav className="feature-nav" aria-label="Main">
      <div className="feature-nav-mark" title="Race Refinery">
        RR
      </div>
      {features.filter((f) => f.nav !== "bottom").map(item)}
      <div className="feature-nav-gap" />
      {features.filter((f) => f.nav === "bottom").map(item)}
    </nav>
  );
}
