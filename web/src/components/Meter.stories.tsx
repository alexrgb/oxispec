import { Meter } from "./Meter";

export default { title: "Meter" };

export const Full = () => <Meter label="Requirements implemented" value={12} max={12} />;

export const Partial = () => <Meter label="Scenarios verified" value={9} max={12} />;

export const Empty = () => <Meter label="Nothing yet" value={0} max={5} />;
