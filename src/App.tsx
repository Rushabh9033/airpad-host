import { useState } from "react";
import { Pair } from "./pages/Pair";
import { StatusPage } from "./pages/Status";

type Tab = "pair" | "status";

export default function App() {
  const [tab, setTab] = useState<Tab>("pair");
  return (
    <div className="app">
      <header>
        <h1>airpad host</h1>
        <nav>
          <button
            className={tab === "pair" ? "active" : ""}
            onClick={() => setTab("pair")}
          >
            Pair
          </button>
          <button
            className={tab === "status" ? "active" : ""}
            onClick={() => setTab("status")}
          >
            Status
          </button>
        </nav>
      </header>
      <main>{tab === "pair" ? <Pair /> : <StatusPage />}</main>
      <footer>
        <small>Airpad Phase 1 host</small>
      </footer>
    </div>
  );
}
