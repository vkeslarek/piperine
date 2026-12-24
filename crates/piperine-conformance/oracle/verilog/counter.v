// The twin of `Counter` (section 12.1 of the specification): an 8-bit counter and the flag that reads the count before the edge.
// Kept from showing: a register of Verilog starts at `x` (Verilator: at 0 or at random) and one of MSL at its initial value, so every register here has one;
// no signal but the clock changes, so no order between an input and an edge is asked. 260 edges: the count passes 255 and wraps.
`timescale 1ns/1ns
module counter(input wire clk, output reg [7:0] count, output reg full);
    initial begin
        count = 8'd0;
        full = 1'b0;
    end
    always @(posedge clk) begin
        count <= count + 8'd1;
        full <= count == 8'd254;
    end
endmodule

module testbench;
    reg clk = 1'b0;
    wire [7:0] count;
    wire full;
    counter dut(.clk(clk), .count(count), .full(full));

    always #5 clk = !clk;

    always_comb $display("clk %0d %b", $time, clk);
    always_comb $display("count %0d %b", $time, count);
    always_comb $display("full %0d %b", $time, full);

    initial #2602 $finish;
endmodule
