interface HeldSignalsProps {
	/** The creature's held signal values by channel (T27.F02). */
	signals: number[] | null;
}

/** The eight held signal values a creature's neighbours read as `NearestK.signalC`. */
export function HeldSignals({ signals }: HeldSignalsProps) {
	if (!signals) {
		return null;
	}

	return (
		<div className="border-b border-slate-800 px-3 py-1.5 space-y-1">
			<div className="flex items-baseline justify-between">
				<span className="text-[10px] text-slate-400 uppercase tracking-wider font-medium">
					Held signals
				</span>
				<span className="text-[10px] text-slate-400 font-mono">
					{signals.filter((v) => v !== 0).length}/{signals.length} nonzero
				</span>
			</div>
			<div className="grid grid-cols-8 gap-1" aria-label="Held signal channels">
				{signals.map((value, i) => (
					<div
						// biome-ignore lint/suspicious/noArrayIndexKey: signal channels are indexed by position
						key={i}
						title={`Signal ${i}: held until the creature rewrites it; neighbours read it as NearestK.signal${i}.`}
						className={`flex flex-col items-center px-1 py-0.5 rounded text-[10px] font-mono ${
							value !== 0 ? "bg-slate-800/80 text-slate-200" : "bg-slate-900/40 text-slate-400"
						}`}
					>
						<span className="text-slate-400">{i}</span>
						<span className="truncate">{value.toFixed(2)}</span>
					</div>
				))}
			</div>
		</div>
	);
}
