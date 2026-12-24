// The twin of `Dff` (section E.1 of the specification) at `T = u8` and `reset: 9`: a register with an active-low asynchronous reset.
// Kept from showing: a four-state `rst_n` that starts low goes from `x` to 0 and is a `negedge` at time 0, where MSL sees no fall (section 13 rule 6), so
// `rst_n` starts high; `q` starts at the reset value, as the parameter `reset` does in MSL. Inputs that change with an edge are written before it, by
// blocking assignments of the one process that drives them all, so the edge reads them applied, as a reaction does (section 12.1.1).
`timescale 1ns/1ns
module flip_flop(input wire clk, input wire rst_n, input wire [7:0] d, output reg [7:0] q);
    initial q = 8'd9;
    always @(posedge clk or negedge rst_n) begin
        if (!rst_n) q <= 8'd9;
        else q <= d;
    end
endmodule

module testbench;
    reg clk = 1'b0;
    reg rst_n = 1'b1;
    reg [7:0] d = 8'd5;
    wire [7:0] q;
    flip_flop dut(.clk(clk), .rst_n(rst_n), .d(d), .q(q));

    initial begin
        #10 clk = 1'b1;                                   // 10: takes 5
        #2 clk = 1'b0;
        #3 rst_n = 1'b0;                                  // 15: resets with no clock edge
        #15 clk = 1'b1;                                   // 30: an edge under reset
        #2 clk = 1'b0;
        #3 begin d = 8'd7; rst_n = 1'b1; end              // 35: the release changes nothing
        #15 clk = 1'b1;                                   // 50: takes 7
        #2 clk = 1'b0;
        #18 begin rst_n = 1'b0; clk = 1'b1; end           // 70: both events in one instant, the reset wins
        #2 clk = 1'b0;
        #3 rst_n = 1'b1;
        #15 begin d = 8'd200; clk = 1'b1; end             // 90: the input changes with the edge and is taken
        #2 clk = 1'b0;
        #3 d = 8'd1;                                      // 95: no edge, not taken
        #10 $finish;
    end

    always_comb $display("clk %0d %b", $time, clk);
    always_comb $display("rst_n %0d %b", $time, rst_n);
    always_comb $display("d %0d %b", $time, d);
    always_comb $display("q %0d %b", $time, q);
endmodule
