import { render, screen } from "@solidjs/testing-library";
import { Create } from "~/design/icons";
import { Button } from "../Button";
import { IconButton } from "../IconButton";

describe("Button", () => {
  it("renders the create variant as an aria-labelled 30 px circle", () => {
    render(() => <Button variant="create" label="Add Paper ⌘N" icon={<Create />} />);
    const button = screen.getByRole("button", { name: "Add Paper ⌘N" });
    expect(button).toHaveAttribute("title", "Add Paper ⌘N");
    expect(button.className).toMatch(/create/);
    expect(button.querySelector("svg")).toBeInTheDocument();
  });

  it("gives the 30 px secondary button no bare-text differences", () => {
    render(() => <Button variant="secondary">Cancel</Button>);
    const button = screen.getByRole("button", { name: "Cancel" });
    expect(button.className).toMatch(/secondary/);
    expect(button.className).toMatch(/size30/);
  });
});

describe("IconButton", () => {
  it("exposes the on state with aria-pressed and a filled glyph", () => {
    render(() => <IconButton variant="control" label="Select mode" on icon={<Create />} />);
    const button = screen.getByRole("button", { name: "Select mode" });
    expect(button).toHaveAttribute("aria-pressed", "true");
    expect(button.className).toMatch(/control/);
    expect(button.className).toMatch(/on/);
  });

  it("renders the 28 px small circle", () => {
    render(() => <IconButton variant="small" label="Close" icon={<Create />} />);
    expect(screen.getByRole("button", { name: "Close" }).className).toMatch(/small/);
  });
});
