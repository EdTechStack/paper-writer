import { render, screen } from "@solidjs/testing-library";
import { hideWriteStates, showWriteStates, StatesBoard } from "../StatesBoard";

describe("09S states board", () => {
  afterEach(() => hideWriteStates());

  it("renders all six write/export states", () => {
    render(() => <StatesBoard />);
    expect(screen.queryByText("Write & export — states")).toBeNull();
    showWriteStates();
    expect(screen.getByText("Write & export — states")).toBeInTheDocument();
    expect(screen.getByText("Export · no exports yet")).toBeInTheDocument();
    expect(screen.getByText("Paper pane · no paper yet")).toBeInTheDocument();
    expect(screen.getByText("Preview · writing engine missing")).toBeInTheDocument();
    expect(screen.getByText("Export sheet · failed")).toBeInTheDocument();
    expect(screen.getByText("Folder pane · empty folder")).toBeInTheDocument();
    expect(screen.getByText("Preview · engine waking up")).toBeInTheDocument();
  });
});
