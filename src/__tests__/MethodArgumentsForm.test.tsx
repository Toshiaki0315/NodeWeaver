import { screen, fireEvent } from "@testing-library/react";
import { renderInEnglish, renderInJapanese } from "./i18n";
import { describe, it, expect, vi } from "vitest";
import { MethodArgumentsForm } from "../components/MethodArgumentsForm";
import type { Argument, ArgumentDirection, UANode } from "../types/nodeset";

const pointType: UANode = {
  nodeClass: "DataType",
  nodeId: "ns=1;i=3008",
  browseName: "1:PointType",
  displayName: { text: "PointType" },
  references: [],
  isAbstract: false,
};

const speed: Argument = {
  name: "Speed",
  dataType: "i=11",
  valueRank: -1,
  description: { locale: "en", text: "Target speed" },
};

const points: Argument = {
  name: "Points",
  dataType: "ns=1;i=3008",
  valueRank: 1,
  arrayDimensions: "3",
};

function renderForm(
  args: Argument[] | null = [speed, points],
  direction: ArgumentDirection = "input",
) {
  const onUpdate = vi.fn();
  renderInEnglish(
    <MethodArgumentsForm
      direction={direction}
      arguments={args}
      dataTypes={[pointType]}
      onUpdate={onUpdate}
    />,
  );
  return onUpdate;
}

function change(label: string, value: string) {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}

function click(name: string) {
  fireEvent.click(screen.getByRole("button", { name }));
}

describe("MethodArgumentsForm", () => {
  it("lists the arguments with built-in types by name", () => {
    renderForm();
    expect(
      screen.getByRole("heading", { name: "InputArguments" }),
    ).toBeInTheDocument();
    expect(screen.getByLabelText("Name 1")).toHaveValue("Speed");
    expect(screen.getByLabelText("DataType 1")).toHaveValue("Double");
    expect(screen.getByLabelText("ValueRank 1")).toHaveValue("-1");
    expect(screen.getByLabelText("ArrayDimensions 1")).toHaveValue("");
    expect(screen.getByLabelText("Description 1")).toHaveValue("Target speed");
    expect(screen.getByLabelText("Name 2")).toHaveValue("Points");
    expect(screen.getByLabelText("DataType 2")).toHaveValue("ns=1;i=3008");
    expect(screen.getByLabelText("ValueRank 2")).toHaveValue("1");
    expect(screen.getByLabelText("ArrayDimensions 2")).toHaveValue("3");
    expect(screen.getByLabelText("Description 2")).toHaveValue("");
    // DataType の候補: 組み込み型と NodeSet の DataType
    const options = Array.from(document.querySelectorAll("datalist option"));
    expect(options.map((o) => o.getAttribute("value"))).toContain("Double");
    expect(
      options.find((o) => o.getAttribute("value") === "ns=1;i=3008"),
    ).toHaveAttribute("label", "PointType");
  });

  it("applies edited arguments and keeps the locale of descriptions", () => {
    const onUpdate = renderForm();
    expect(screen.getByRole("button", { name: "Apply" })).toBeDisabled();
    change("Name 1", " Velocity ");
    change("DataType 1", " Float ");
    change("ValueRank 1", "1");
    change("ArrayDimensions 1", " 2 ");
    change("Description 1", "Wanted speed");
    change("Description 2", "Corners");
    click("Apply");
    expect(onUpdate).toHaveBeenCalledWith([
      {
        name: "Velocity",
        dataType: "Float",
        valueRank: 1,
        arrayDimensions: "2",
        description: { locale: "en", text: "Wanted speed" },
      },
      {
        name: "Points",
        dataType: "ns=1;i=3008",
        valueRank: 1,
        arrayDimensions: "3",
        description: { text: "Corners" },
      },
    ]);
  });

  it("adds, reorders and removes arguments", () => {
    const onUpdate = renderForm();
    click("Move argument 2 up");
    expect(screen.getByLabelText("Name 1")).toHaveValue("Points");
    click("Move argument 1 down");
    expect(screen.getByLabelText("Name 1")).toHaveValue("Speed");
    expect(
      screen.getByRole("button", { name: "Move argument 1 up" }),
    ).toBeDisabled();
    expect(
      screen.getByRole("button", { name: "Move argument 2 down" }),
    ).toBeDisabled();

    click("Add argument");
    expect(screen.getByLabelText("ValueRank 3")).toHaveValue("-1");
    // 名前と DataType がそろうまで適用できない
    expect(screen.getByRole("button", { name: "Apply" })).toBeDisabled();
    change("Name 3", "Mode");
    expect(screen.getByRole("button", { name: "Apply" })).toBeDisabled();
    change("DataType 3", "Int32");
    click("Remove argument 1");
    click("Apply");
    expect(onUpdate).toHaveBeenCalledWith([
      {
        name: "Points",
        dataType: "ns=1;i=3008",
        valueRank: 1,
        arrayDimensions: "3",
      },
      { name: "Mode", dataType: "Int32", valueRank: -1 },
    ]);
  });

  it("can remove every argument", () => {
    const onUpdate = renderForm([speed], "output");
    expect(
      screen.getByRole("heading", { name: "OutputArguments" }),
    ).toBeInTheDocument();
    click("Remove argument 1");
    expect(screen.getByText("No arguments")).toBeInTheDocument();
    click("Apply");
    expect(onUpdate).toHaveBeenCalledWith([]);
  });

  it("keeps unknown value ranks selectable", () => {
    renderForm([{ ...speed, valueRank: 4 }]);
    expect(screen.getByLabelText("ValueRank 1")).toHaveValue("4");
  });

  it("does not edit arguments it cannot read", () => {
    renderForm(null);
    expect(
      screen.getByRole("heading", { name: "InputArguments" }),
    ).toBeInTheDocument();
    expect(
      screen.getByText(
        "These arguments are not stored as a list of Arguments, so they cannot be edited here",
      ),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Apply" }),
    ).not.toBeInTheDocument();
  });

  it("shows labels in Japanese", () => {
    renderInJapanese(
      <MethodArgumentsForm
        direction="input"
        arguments={[]}
        dataTypes={[]}
        onUpdate={vi.fn()}
      />,
    );
    expect(screen.getByText("引数はありません")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "引数を追加" }));
    expect(
      screen.getByRole("button", { name: "引数 1 を削除" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "引数 1 を上へ移動" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "引数 1 を下へ移動" }),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "適用" })).toBeInTheDocument();
  });
});
